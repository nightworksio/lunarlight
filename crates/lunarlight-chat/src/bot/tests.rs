use lunarlight_http::Method;
use lunarlight_testkit::exchange::header;

use super::*;

#[test]
fn each_cloud_names_the_hosts_microsoft_documents_for_it() {
    assert_eq!(Cloud::default(), Cloud::Public);
    let hosts = |cloud: Cloud| {
        (
            cloud.name(),
            cloud.signs_in_at().login(),
            cloud.tenant(),
            cloud.resource(),
            cloud.service(),
            cloud.bot_framework().metadata(),
            cloud.bot_framework().issuer(),
        )
    };
    assert_eq!(
        Cloud::ALL.map(hosts),
        [
            (
                "public",
                "https://login.microsoftonline.com",
                "botframework.com",
                "https://api.botframework.com",
                "https://smba.trafficmanager.net/teams",
                "https://login.botframework.com/v1/.well-known/openidconfiguration",
                "https://api.botframework.com",
            ),
            (
                "us_government",
                "https://login.microsoftonline.us",
                "MicrosoftServices.onmicrosoft.us",
                "https://api.botframework.us",
                "https://smba.infra.gov.teams.microsoft.us/teams",
                "https://login.botframework.azure.us/v1/.well-known/openidconfiguration",
                "https://api.botframework.us",
            ),
            (
                "us_government_dod",
                "https://login.microsoftonline.us",
                "MicrosoftServices.onmicrosoft.us",
                "https://api.botframework.us",
                "https://smba.infra.dod.teams.microsoft.us/teams",
                "https://login.botframework.azure.us/v1/.well-known/openidconfiguration",
                "https://api.botframework.us",
            ),
        ]
    );
}

#[test]
fn a_bot_signs_in_for_its_resource_under_its_tenant_or_the_framework_s() {
    let secret = || Secret::new("hidden-secret".to_owned());
    let request = Cloud::Public.sign_in("app-1", secret(), None).unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://login.microsoftonline.com/botframework.com/oauth2/v2.0/token"
    );
    assert!(request.sealed);
    assert!(!format!("{request:?}{request}").contains("hidden"));
    let body = String::from_utf8(request.body.clone()).unwrap();
    assert!(
        body.contains("scope=https%3A%2F%2Fapi.botframework.com%2F.default"),
        "{body}"
    );
    assert!(body.contains("client_id=app-1"), "{body}");
    assert!(body.contains("grant_type=client_credentials"), "{body}");
    assert_eq!(
        header(&request, "content-type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    let own = Tenant::new("contoso.onmicrosoft.us").unwrap();
    let request = Cloud::UsGovernment
        .sign_in("app-1", secret(), Some(&own))
        .unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://login.microsoftonline.us/contoso.onmicrosoft.us/oauth2/v2.0/token"
    );
    let body = String::from_utf8(request.body.clone()).unwrap();
    assert!(
        body.contains("scope=https%3A%2F%2Fapi.botframework.us%2F.default"),
        "{body}"
    );
    assert!(
        Cloud::Public
            .sign_in("", Secret::new(String::new()), None)
            .is_err()
    );
}
