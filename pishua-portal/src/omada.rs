use std::{fmt, time::Duration};

use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::portal::Opening;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arrival {
    pub client_mac: String,
    pub client_ip: String,
    pub ap_mac: String,
    pub ssid_name: String,
    pub radio_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pass {
    pub id: String,
    pub mac: String,
    pub valid: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Online {
    pub mac: String,
    #[serde(default)]
    pub ip: String,
}

#[derive(Clone)]
pub struct OmadaLogin {
    pub address: String,
    pub name: String,
    pub password: String,
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Debug)]
pub enum OmadaError {
    NoAnswer(reqwest::Error),
    Refused { code: i64, msg: String },
}

impl fmt::Display for OmadaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OmadaError::NoAnswer(err) => write!(f, "no answer from Omada: {err}"),
            OmadaError::Refused { code, msg } => write!(f, "Omada refused ({code}): {msg}"),
        }
    }
}

impl std::error::Error for OmadaError {}

impl From<reqwest::Error> for OmadaError {
    fn from(err: reqwest::Error) -> Self {
        OmadaError::NoAnswer(err)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reply {
    error_code: i64,
    #[serde(default)]
    msg: String,
    #[serde(default)]
    result: Value,
}

#[derive(Deserialize)]
struct ListPage<T> {
    data: Vec<T>,
}

async fn send(request: RequestBuilder) -> Result<Value, OmadaError> {
    let reply: Reply = request.send().await?.json().await?;
    if reply.error_code != 0 {
        return Err(OmadaError::Refused {
            code: reply.error_code,
            msg: reply.msg,
        });
    }
    Ok(reply.result)
}

fn read_text(value: &Value, key: &str) -> Result<String, OmadaError> {
    value[key]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| OmadaError::Refused {
            code: -1,
            msg: format!("missing '{key}' in Omada reply"),
        })
}

fn read_list<T: DeserializeOwned>(value: Value) -> Result<Vec<T>, OmadaError> {
    let page: ListPage<T> = serde_json::from_value(value).map_err(|err| OmadaError::Refused {
        code: -1,
        msg: format!("unexpected list from Omada: {err}"),
    })?;
    Ok(page.data)
}

pub struct Omada {
    client: Client,
    address: String,
    id: String,
    site: String,
    csrf: String,
    access: String,
}

impl Omada {
    pub async fn log_in(login: &OmadaLogin) -> Result<Self, OmadaError> {
        let client = Client::builder()
            .cookie_store(true)
            .timeout(Duration::from_secs(20))
            .danger_accept_invalid_certs(true)
            .build()?;

        let address = login.address.trim_end_matches('/').to_string();

        // 1. Controller ID
        let info = send(client.get(format!("{address}/api/info"))).await?;
        let id = read_text(&info, "omadacId")?;

        // 2. Hotspot operator login (also stores session cookie)
        let hotspot = send(
            client
                .post(format!("{address}/{id}/api/v2/hotspot/login"))
                .json(&json!({
                    "name": login.name,
                    "password": login.password,
                })),
        )
        .await?;
        let csrf = read_text(&hotspot, "token")?;

        // 3. Open API token
        let token = send(
            client
                .post(format!(
                    "{address}/openapi/authorize/token?grant_type=client_credentials"
                ))
                .json(&json!({
                    "omadacId": id,
                    "client_id": login.client_id,
                    "client_secret": login.client_secret,
                })),
        )
        .await?;
        let access = read_text(&token, "accessToken")?;

        // 4. Site ID (must be exactly one site)
        let sites_val = send(
            client
                .get(format!(
                    "{address}/openapi/v1/{id}/sites?page=1&pageSize=100"
                ))
                .header("Authorization", format!("AccessToken={access}")),
        )
        .await?;
        let sites = sites_val["data"]
            .as_array()
            .ok_or_else(|| OmadaError::Refused {
                code: -1,
                msg: "missing 'data' in Omada sites reply".to_string(),
            })?;
        if sites.len() != 1 {
            return Err(OmadaError::Refused {
                code: -1,
                msg: format!("expected 1 Omada site, found {}", sites.len()),
            });
        }
        let site = read_text(&sites[0], "siteId")?;

        Ok(Self {
            client,
            address,
            id,
            site,
            csrf,
            access,
        })
    }

    pub async fn passes(&self) -> Result<Vec<Pass>, OmadaError> {
        let url = format!(
            "{}/{}/api/v2/hotspot/sites/{}/clients?currentPage=1&currentPageSize=1000",
            self.address, self.id, self.site
        );
        let value = send(self.client.get(url).header("Csrf-Token", &self.csrf)).await?;
        read_list(value)
    }

    pub async fn online(&self) -> Result<Vec<Online>, OmadaError> {
        let url = format!(
            "{}/openapi/v1/{}/sites/{}/clients?page=1&pageSize=1000",
            self.address, self.id, self.site
        );
        let value = send(
            self.client
                .get(url)
                .header("Authorization", format!("AccessToken={}", self.access)),
        )
        .await?;
        read_list(value)
    }

    pub async fn open(&self, opening: &Opening) -> Result<(), OmadaError> {
        let url = format!("{}/{}/api/v2/hotspot/extPortal/auth", self.address, self.id);
        let d = &opening.device;
        send(
            self.client
                .post(url)
                .header("Csrf-Token", &self.csrf)
                .json(&json!({
                    "clientMac": d.client_mac,
                    "clientIp": d.client_ip,
                    "apMac": d.ap_mac,
                    "ssidName": d.ssid_name,
                    "radioId": d.radio_id,
                    "authType": "4",
                    "time": "43200000",
                    "downloadRateLimitKbps": opening.download_kbps.to_string(),
                    "uploadRateLimitKbps": opening.upload_kbps.to_string(),
                    "totalTrafficLimitBytes": "0",
                    "originUrl": "",
                })),
        )
        .await?;
        Ok(())
    }

    pub async fn close(&self, pass_id: &str) -> Result<(), OmadaError> {
        let url = format!(
            "{}/{}/api/v2/hotspot/sites/{}/cmd/clients/{pass_id}/disconnect",
            self.address, self.id, self.site
        );
        send(self.client.post(url).header("Csrf-Token", &self.csrf)).await?;
        Ok(())
    }
}
