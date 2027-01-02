//! What Lambda gives an application: its region and its role's
//! credentials, as Lambda sets them, and the ports made of them.

use std::fmt;
use std::io::Stderr;
use std::sync::Arc;

use lunarlight_aws::s3;
use lunarlight_aws::{
    ACCESS_KEY_ID, Credentials, REGION, SECRET_ACCESS_KEY, SESSION_TOKEN, configured,
    configured_region, shown_endpoint,
};
use lunarlight_clock::Clock;
use lunarlight_files::ObjectsError;
use lunarlight_files_s3::{Bucket, S3Files, S3Objects};
use lunarlight_http::Http;
use lunarlight_log::{LogForm, LogLines};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::StoreError;
use lunarlight_store_dynamodb::{DynamoDbKv, Table};

use crate::sqs::{SERVICE_ID, Sqs};

/// The store a host makes, over the client, the clock and the source of
/// random bytes it shares with every other port it makes.
type Store<H, K, R> = DynamoDbKv<Arc<H>, Arc<K>, Arc<R>>;

/// The files a host keeps in a bucket, over the client and the clock it
/// shares with every other port it makes.
type Files<H, K> = S3Files<Arc<H>, Arc<K>>;

/// `DynamoDB`'s identifier, which the variable naming its own endpoint is
/// made from: `AWS_ENDPOINT_URL_DYNAMODB`.
const DYNAMODB_ID: &str = "DynamoDB";

/// What Lambda gives an application: the function's region, the
/// credentials of its role, the client every request of the application
/// is sent through, a clock and a source of random bytes; and the ports
/// made of them, a store in a `DynamoDB` table, SQS, and files in an S3
/// bucket.
///
/// Lambda sets the region and the credentials in the function's
/// environment, `AWS_REGION`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`
/// and `AWS_SESSION_TOKEN`, and they hold for as long as the function's
/// process runs. An endpoint named by `AWS_ENDPOINT_URL_DYNAMODB`,
/// `AWS_ENDPOINT_URL_SQS`, `AWS_ENDPOINT_URL_S3` or `AWS_ENDPOINT_URL` is
/// the one each service is reached at, as the AWS SDKs read them: a local
/// stand-in for a test.
///
/// The client, the clock and the source are each shared, so every port
/// made here is given the same ones.
pub struct Host<H, K, R> {
    region: String,
    credentials: Credentials,
    dynamodb: Option<String>,
    sqs: Option<String>,
    s3: Option<String>,
    http: Arc<H>,
    clock: Arc<K>,
    random: Arc<R>,
}

/// The region and the endpoints, each by its origin alone; never the
/// credentials, nor the client. An endpoint is read as its port is made,
/// which refuses one with a login in it, so it is not shown with its
/// password before.
impl<H, K, R> fmt::Debug for Host<H, K, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = |endpoint: &Option<String>| endpoint.as_deref().map(shown_endpoint);
        f.debug_struct("Host")
            .field("region", &self.region)
            .field("dynamodb", &shown(&self.dynamodb))
            .field("sqs", &shown(&self.sqs))
            .field("s3", &shown(&self.s3))
            .finish_non_exhaustive()
    }
}

/// A variable Lambda sets that is not set, or is empty: the program is not
/// running as a Lambda function, or its role gave it no credentials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NotALambda(&'static str);

impl NotALambda {
    /// The variable.
    #[must_use]
    pub const fn variable(&self) -> &'static str {
        self.0
    }

    /// The kind of the error, `unset`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unset"
    }
}

impl fmt::Display for NotALambda {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the variable {} is not set", self.0)
    }
}

impl std::error::Error for NotALambda {}

impl<H, K, R> Host<H, K, R> {
    /// What Lambda gives, read from `vars`, the process's environment,
    /// with `http`, `clock` and `random`.
    ///
    /// `vars` is handed in, so this reads no environment of its own: pass
    /// `|name| std::env::var(name).ok()` for the process's.
    ///
    /// # Errors
    ///
    /// [`NotALambda`] where the region, the access key's id or its secret is not
    /// set. The region is read as the AWS SDKs read it, `AWS_REGION` and
    /// then `AWS_DEFAULT_REGION`, and is told as `AWS_REGION`, the one
    /// Lambda sets. A session token is read where there is one: long-lived
    /// keys have none.
    pub fn from_vars(
        vars: impl Fn(&str) -> Option<String>,
        http: H,
        clock: K,
        random: R,
    ) -> Result<Self, NotALambda> {
        let set = |name: &'static str| {
            let value = vars(name).filter(|value| !value.is_empty());
            value.ok_or(NotALambda(name))
        };
        let key = |name: &'static str| set(name).map(|value| Secret::named(name, value));
        let mut credentials = Credentials::new(key(ACCESS_KEY_ID)?, key(SECRET_ACCESS_KEY)?);
        if let Ok(token) = key(SESSION_TOKEN) {
            credentials = credentials.with_session_token(token);
        }
        Ok(Self {
            region: configured_region(&vars).map_err(|_| NotALambda(REGION))?,
            credentials,
            dynamodb: configured(DYNAMODB_ID, &vars),
            sqs: configured(SERVICE_ID, &vars),
            s3: configured(s3::SERVICE_ID, &vars),
            http: Arc::new(http),
            clock: Arc::new(clock),
            random: Arc::new(random),
        })
    }

    /// The function's region.
    #[must_use]
    pub fn region(&self) -> &str {
        &self.region
    }

    /// The client every request of the application is sent through.
    #[must_use]
    pub fn http(&self) -> Arc<H> {
        Arc::clone(&self.http)
    }

    /// The clock.
    #[must_use]
    pub fn clock(&self) -> Arc<K> {
        Arc::clone(&self.clock)
    }

    /// A sink for the application's lines that writes each to the program's
    /// standard error, which Lambda sends to its `CloudWatch` log, as an object
    /// of JSON on a line of its own.
    ///
    /// Its `level` and its `timestamp` are the two Lambda reads of a line
    /// where the function's log format is JSON, to filter by the function's
    /// log level: a line without either is taken as `INFO`. A line is
    /// written as it is logged, and not kept, as Lambda may freeze the
    /// program once it has answered.
    #[must_use]
    pub fn log(&self) -> LogLines<Stderr> {
        LogLines::stderr(LogForm::Json)
    }

    /// The source of random bytes.
    #[must_use]
    pub fn random(&self) -> Arc<R> {
        Arc::clone(&self.random)
    }
}

impl<H, K, R> Host<H, K, R>
where
    H: Http + Send,
    K: Clock + Send,
    R: Random + Send,
{
    /// The store in the `DynamoDB` table `table`, in the function's region,
    /// each write's versionstamp drawn from the source of random bytes.
    ///
    /// The table is one that this region alone reaches, or a global table with
    /// multi-Region strong consistency (MRSC). A function that runs in several
    /// regions names one in each, so its table is of the second kind: over a
    /// global table whose regions lag, each region lets a writer through, and a
    /// lease has a holder in each.
    ///
    /// # Errors
    ///
    /// [`StoreError`] where the region is not the name of one, or the
    /// endpoint named for `DynamoDB` is no base URL of a host.
    pub fn one_region_or_mrsc(&self, table: &str) -> Result<Store<H, K, R>, StoreError> {
        DynamoDbKv::one_region_or_mrsc(
            self.table(table),
            self.credentials.clone(),
            self.http(),
            self.clock(),
            self.random(),
        )
    }

    /// The `DynamoDB` table `name`, in the function's region.
    fn table(&self, name: &str) -> Table {
        Table {
            name: name.to_owned(),
            region: self.region.clone(),
            endpoint: self.dynamodb.clone(),
        }
    }

    /// The files kept in the S3 bucket `bucket`, in the function's region,
    /// behind the kit's files port: each directory a marker, each write
    /// whole.
    ///
    /// The role needs `s3:GetObject`, `s3:PutObject` and `s3:DeleteObject`
    /// on the bucket's objects, and `s3:ListBucket` on the bucket, without
    /// which S3 answers a file that is not there as a refusal. A file written
    /// a piece at a time, as a `StagedFiles`, needs
    /// `s3:AbortMultipartUpload` too, and a sweep
    /// `s3:ListBucketMultipartUploads` on the bucket.
    ///
    /// # Errors
    ///
    /// [`ObjectsError`] where the region is not the name of one, the
    /// endpoint named for S3 is no base URL of a host, or `bucket` is not a
    /// name S3 gives a bucket.
    pub fn files(&self, bucket: &str) -> Result<Files<H, K>, ObjectsError> {
        let bucket = Bucket {
            name: bucket.to_owned(),
            region: self.region.clone(),
            endpoint: self.s3.clone(),
        };
        let objects = S3Objects::new(&bucket, self.credentials.clone(), self.http(), self.clock())?;
        Ok(S3Files::new(objects))
    }

    /// SQS in the function's region: the [`Sender`](lunarlight_queue::Sender)
    /// an application sends its messages with, and what its
    /// [`Deliveries`](crate::Deliveries) settles them through.
    ///
    /// # Errors
    ///
    /// [`lunarlight_aws::Error`] where the region is not the name of one,
    /// or the endpoint named for SQS is no base URL of a host.
    pub fn sqs(&self) -> Result<Sqs<Arc<H>, Arc<K>>, lunarlight_aws::Error> {
        Sqs::new(
            &self.region,
            self.sqs.as_deref(),
            self.credentials.clone(),
            self.http(),
            self.clock(),
        )
    }
}

#[cfg(test)]
mod tests;
