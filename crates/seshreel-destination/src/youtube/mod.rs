pub mod client;
pub mod oauth;

pub use client::{YoutubeClient, YoutubeUploadMetadata};
pub use oauth::{
    SECRET_YT_CLIENT, SECRET_YT_TOKENS, YoutubeClientCredentials, YoutubeOAuthTokens,
    generate_pkce_pair, parse_client_credentials, refresh_access_token, run_oauth_loopback_flow,
};

#[cfg(test)]
mod tests {
    use super::*;
    use seshreel_core::YoutubePrivacy;

    #[test]
    fn parses_installed_and_web_client_secret_json() {
        let installed = r#"{"installed":{"client_id":"cid-1","client_secret":"sec-1"}}"#;
        let c1 = parse_client_credentials(installed).expect("installed");
        assert_eq!(c1.client_id, "cid-1");
        assert_eq!(c1.client_secret, "sec-1");

        let web = r#"{"web":{"client_id":"cid-2","client_secret":"sec-2"}}"#;
        let c2 = parse_client_credentials(web).expect("web");
        assert_eq!(c2.client_id, "cid-2");
    }

    #[test]
    fn pkce_pair_is_non_empty_and_url_safe() {
        let (v, c) = generate_pkce_pair();
        assert!(v.len() >= 40);
        assert!(c.len() >= 40);
        assert!(!c.contains('+') && !c.contains('/') && !c.contains('='));
    }

    #[test]
    fn appends_shorts_hashtag_when_is_short_enabled() {
        let meta = YoutubeUploadMetadata {
            title: "Vistoria na UBS".into(),
            description: "Acompanhamento semanal.".into(),
            tags: vec!["cidade".into()],
            privacy: YoutubePrivacy::Unlisted,
            is_short: true,
            short_auto_hashtag: true,
        };
        let body = meta.to_request_body();
        assert!(body["snippet"]["title"].as_str().unwrap().contains("#Shorts"));
        assert!(body["snippet"]["description"].as_str().unwrap().contains("#Shorts"));
        assert_eq!(body["status"]["privacyStatus"], "unlisted");
    }
}
