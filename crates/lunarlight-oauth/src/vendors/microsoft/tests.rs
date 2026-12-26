use lunarlight_secret::Secret;

use super::*;
use crate::{Client, Grant};

fn tenant(text: &str) -> Tenant {
    Tenant::new(text).unwrap()
}

#[test]
fn each_cloud_names_the_hosts_microsoft_documents_for_it() {
    assert_eq!(Cloud::default(), Cloud::Public);
    let hosts: Vec<_> = Cloud::ALL
        .iter()
        .map(|cloud| (cloud.name(), cloud.login(), cloud.graph()))
        .collect();
    assert_eq!(
        hosts,
        [
            (
                "public",
                "https://login.microsoftonline.com",
                "https://graph.microsoft.com"
            ),
            (
                "us_government",
                "https://login.microsoftonline.us",
                "https://graph.microsoft.us"
            ),
            (
                "us_government_dod",
                "https://login.microsoftonline.us",
                "https://dod-graph.microsoft.us"
            ),
            (
                "china",
                "https://login.chinacloudapi.cn",
                "https://microsoftgraph.chinacloudapi.cn"
            ),
        ]
    );
    let audiences: Vec<_> = Cloud::ALL
        .iter()
        .map(|cloud| cloud.federation_audience())
        .collect();
    assert_eq!(
        audiences,
        [
            "api://AzureADTokenExchange",
            "api://AzureADTokenExchangeUSGov",
            "api://AzureADTokenExchangeUSGov",
            "api://AzureADTokenExchangeChina",
        ]
    );
}

#[test]
fn a_tenants_endpoints_have_it_in_their_path() {
    let contoso = tenant("contoso.onmicrosoft.com");
    assert_eq!(
        Cloud::Public.token_url(&contoso),
        "https://login.microsoftonline.com/contoso.onmicrosoft.com/oauth2/v2.0/token"
    );
    assert_eq!(
        Cloud::UsGovernment.authorize_url(&contoso),
        "https://login.microsoftonline.us/contoso.onmicrosoft.com/oauth2/v2.0/authorize"
    );
    assert_eq!(
        Cloud::China.openid_configuration(&tenant("common")),
        "https://login.chinacloudapi.cn/common/v2.0/.well-known/openid-configuration"
    );
}

#[test]
fn a_tenant_is_an_id_a_domain_or_one_of_three_words() {
    for (text, kind, one) in [
        ("3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b67", TenantKind::Id, true),
        ("3F2A1C4E-8B7D-4E6A-9C5B-1D2E3F4A5B6C", TenantKind::Id, true),
        ("contoso.onmicrosoft.com", TenantKind::Domain, true),
        ("Contoso.com", TenantKind::Domain, true),
        ("common", TenantKind::Common, false),
        ("organizations", TenantKind::Organizations, false),
        ("consumers", TenantKind::Consumers, false),
    ] {
        let read = tenant(text);
        assert_eq!(read.kind(), kind, "{text}");
        assert_eq!(read.is_one(), one, "{text}");
        assert_eq!(read.as_str(), text);
        assert_eq!(read.as_ref(), text);
        assert_eq!(read.to_string(), text);
        assert_eq!(text.parse::<Tenant>(), Ok(read));
    }
    let names: Vec<_> = [
        TenantKind::Id,
        TenantKind::Domain,
        TenantKind::Common,
        TenantKind::Organizations,
        TenantKind::Consumers,
    ]
    .iter()
    .map(|kind| kind.name())
    .collect();
    assert_eq!(
        names,
        ["id", "domain", "common", "organizations", "consumers"]
    );
}

#[test]
fn a_tenant_that_would_be_another_path_or_no_tenant_is_refused() {
    for text in [
        "",
        ".",
        "..",
        "contoso",
        "Common",
        "COMMON",
        "contoso.onmicrosoft.com.",
        "contoso.onmicrosoft.com/oauth2",
        "contoso.onmicrosoft.com?x=1",
        "contoso.onmicrosoft.com#x",
        "../common",
        "con toso.com",
        "contoso.com%2F..",
        "user@contoso.com",
        "-contoso.com",
        "contoso.123",
        "10.0.0.1",
        "3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b6",
        "3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b677",
        "3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b67-",
        "3f2a1c4e8b7d4e6a9c5b1d2e3f4a5b6c",
        "{3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b67}",
        "3f2a1c4g-8b7d-4e6a-9c5b-1d2e3f4a5b6c",
        "3f2a1c4e-8b7d-4e6a-9c5b1-d2e3f4a5b6c",
    ] {
        assert_eq!(
            Tenant::new(text),
            Err(Error::new(Reason::Setting)),
            "{text:?}"
        );
    }
}

#[test]
fn a_resources_default_scope_has_one_slash_before_it() {
    assert_eq!(
        default_scope("https://graph.microsoft.com"),
        "https://graph.microsoft.com/.default"
    );
    assert_eq!(
        default_scope("https://graph.microsoft.com/"),
        "https://graph.microsoft.com/.default"
    );
    assert_eq!(default_scope("api://my-api//"), "api://my-api/.default");
}

#[test]
fn an_app_signs_in_with_its_secret_for_its_resources_default_scope() {
    let request = Grant::client_credentials()
        .scope(&default_scope(Cloud::Public.graph()))
        .request(
            &Cloud::Public.token_url(&tenant("contoso.onmicrosoft.com")),
            &Client::post("app", Secret::new("s3cret".to_owned())),
        )
        .unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://login.microsoftonline.com/contoso.onmicrosoft.com/oauth2/v2.0/token"
    );
    assert_eq!(
        String::from_utf8_lossy(&request.body),
        "grant_type=client_credentials&scope=https%3A%2F%2Fgraph.microsoft.com%2F.default&client_id=app&client_secret=s3cret"
    );
}

#[test]
fn an_issuer_is_known_for_a_tenant_named_by_its_id_and_in_china_on_another_host() {
    let id = tenant("3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b6c");
    let issuers: Vec<_> = Cloud::ALL
        .iter()
        .map(|cloud| cloud.issuer(&id).unwrap())
        .collect();
    assert_eq!(
        issuers,
        [
            "https://login.microsoftonline.com/3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b6c/v2.0",
            "https://login.microsoftonline.us/3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b6c/v2.0",
            "https://login.microsoftonline.us/3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b6c/v2.0",
            "https://login.partner.microsoftonline.cn/3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b6c/v2.0",
        ]
    );
    for text in [
        "contoso.onmicrosoft.com",
        "common",
        "organizations",
        "consumers",
    ] {
        for cloud in Cloud::ALL {
            assert_eq!(cloud.issuer(&tenant(text)), None, "{text}");
        }
    }
}

#[test]
fn a_metadata_document_is_read_for_the_issuer_it_names_and_not_for_its_address() {
    use lunarlight_http::{Headers, Response};

    use crate::Metadata;

    let id = tenant("3f2a1c4e-8b7d-4e6a-9c5b-1d2e3f4a5b6c");
    let issuer = Cloud::China.issuer(&id).unwrap();
    let body = format!(
        r#"{{"issuer":"{issuer}","token_endpoint":"{}"}}"#,
        Cloud::China.token_url(&id)
    );
    let response = Response::new(200, Headers::new(), body);
    let read = Metadata::read(&response, &issuer).unwrap();
    assert_eq!(
        read.token_endpoint(),
        Some(Cloud::China.token_url(&id).as_str())
    );
    let asked_at = Cloud::China.openid_configuration(&id);
    let asked_at = asked_at.trim_end_matches("/.well-known/openid-configuration");
    assert!(Metadata::read(&response, asked_at).is_err());
}

#[test]
fn a_form_is_of_one_tenant_and_never_of_microsoft_graph() {
    const ID: &str = "aaaabbbb-0000-cccc-1111-dddd2222eeee";
    for cloud in Cloud::ALL {
        let form = token_form(cloud, &tenant(ID)).unwrap();
        let issuer = cloud.issuer(&tenant(ID)).unwrap();
        assert_eq!(form.suits(&issuer), Ok(()), "{issuer}");
        let other = issuer.replace("aaaabbbb", "bbbbcccc");
        assert!(form.suits(&other).is_err(), "{other}");
        let graph = cloud.graph();
        for audience in [
            graph.to_owned(),
            format!("{graph}/"),
            "00000003-0000-0000-c000-000000000000".to_owned(),
        ] {
            assert!(form.is_apart(std::slice::from_ref(&audience)), "{audience}");
        }
        assert!(!form.is_apart(&[ID.to_owned()]));
    }
    for unnamed in ["common", "organizations", "consumers", "contoso.example"] {
        let refused = token_form(Cloud::Public, &tenant(unnamed)).unwrap_err();
        assert_eq!(refused.reason(), Reason::Setting, "{unnamed}");
    }
}
