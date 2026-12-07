//! How a provider's requests are let in: a key the core keeps, or the headers a plugin's
//! sign-in gives, renewed once when the server refuses them.

use anyhow::Result;
use reqwest::{
    RequestBuilder, Response, StatusCode,
    header::{AUTHORIZATION, HeaderValue},
};

use super::http;
use crate::{config::ProviderConfig, providers::plugged::SignedIn};

#[derive(Clone)]
pub enum Auth {
    /// None for a server that takes no key, such as a local one.
    Key(Option<HeaderValue>),
    SignedIn(Box<SignedIn>),
}

impl Auth {
    /// The config's key as a bearer token.
    pub fn key(config: &ProviderConfig) -> Result<Self> {
        Ok(Self::Key(http::sensitive_header(
            &config.api_key.0,
            "Bearer ",
        )?))
    }

    /// Sends the request `build` makes. A sign-in whose headers are refused as
    /// unauthorized gets new ones and sends it once more.
    pub async fn send(
        &self,
        build: impl Fn() -> RequestBuilder,
        failed: impl Fn(reqwest::Error) -> anyhow::Error,
    ) -> Result<Response> {
        match self {
            Self::Key(key) => {
                let request = match key {
                    Some(key) => build().header(AUTHORIZATION, key.clone()),
                    None => build(),
                };
                Ok(request.send().await.map_err(failed)?)
            }
            Self::SignedIn(signed_in) => {
                let mut refused = false;
                loop {
                    let headers = signed_in.headers(refused).await?;
                    let response = build().headers(headers).send().await.map_err(&failed)?;
                    if response.status() != StatusCode::UNAUTHORIZED || refused {
                        return Ok(response);
                    }
                    refused = true;
                }
            }
        }
    }
}
