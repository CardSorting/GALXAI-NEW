// [LAYER: INFRASTRUCTURE]
use std::time::Duration;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::mpsc;

use crate::domain::types::FabricError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedisEndpoint {
    pub host_port: String,
    pub password: Option<String>,
}

impl RedisEndpoint {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        let trimmed = raw.trim();
        let rest = trimmed.strip_prefix("redis://").unwrap_or(trimmed);
        if rest.is_empty() {
            return Err(FabricError::BadRequest(
                "Invalid Redis URL: empty address".to_string(),
            ));
        }
        let (auth_part, host_part) = match rest.rsplit_once('@') {
            Some((auth, host)) => (Some(auth), host),
            None => (None, rest),
        };
        let host_port = host_part.split('/').next().unwrap_or("").trim();
        if host_port.is_empty() || !host_port.contains(':') {
            return Err(FabricError::BadRequest(format!(
                "Invalid Redis endpoint '{raw}': expected host:port"
            )));
        }
        let password = auth_part.and_then(|a| {
            let p = a.split_once(':').map(|(_, pass)| pass).unwrap_or(a);
            if p.is_empty() {
                None
            } else {
                Some(p.to_string())
            }
        });
        Ok(Self {
            host_port: host_port.to_string(),
            password,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RespValue {
    SimpleString(String),
    Error(String),
    Integer(i64),
    BulkString(Option<Vec<u8>>),
    Array(Option<Vec<RespValue>>),
}

pub fn encode_resp_command(args: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    out.extend_from_slice(format!("*{}\r\n", args.len()).as_bytes());
    for arg in args {
        out.extend_from_slice(format!("${}\r\n", arg.len()).as_bytes());
        out.extend_from_slice(arg);
        out.extend_from_slice(b"\r\n");
    }
    out
}

async fn read_crlf_line<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<String, String> {
    let mut line = String::new();
    let n = reader
        .read_line(&mut line)
        .await
        .map_err(|e| format!("RESP read error: {e}"))?;
    if n == 0 {
        return Err("RESP EOF".to_string());
    }
    while line.ends_with('\n') || line.ends_with('\r') {
        line.pop();
    }
    Ok(line)
}

pub fn read_resp_value<'a, R: AsyncBufRead + Unpin + Send>(
    reader: &'a mut R,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<RespValue, String>> + Send + 'a>> {
    Box::pin(async move {
        let line = read_crlf_line(reader).await?;
        let (prefix, rest) = line
            .split_at_checked(1)
            .ok_or_else(|| "Empty RESP line".to_string())?;
        match prefix {
            "+" => Ok(RespValue::SimpleString(rest.to_string())),
            "-" => Ok(RespValue::Error(rest.to_string())),
            ":" => {
                let v = rest
                    .parse::<i64>()
                    .map_err(|e| format!("Invalid RESP integer '{rest}': {e}"))?;
                Ok(RespValue::Integer(v))
            }
            "$" => {
                let len = rest
                    .parse::<isize>()
                    .map_err(|e| format!("Invalid RESP bulk length '{rest}': {e}"))?;
                if len < 0 {
                    return Ok(RespValue::BulkString(None));
                }
                let ulen = len as usize;
                let mut buf = vec![0u8; ulen + 2];
                reader
                    .read_exact(&mut buf)
                    .await
                    .map_err(|e| format!("RESP bulk read error: {e}"))?;
                buf.truncate(ulen);
                Ok(RespValue::BulkString(Some(buf)))
            }
            "*" => {
                let count = rest
                    .parse::<isize>()
                    .map_err(|e| format!("Invalid RESP array length '{rest}': {e}"))?;
                if count < 0 {
                    return Ok(RespValue::Array(None));
                }
                let mut items = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    items.push(read_resp_value(reader).await?);
                }
                Ok(RespValue::Array(Some(items)))
            }
            other => Err(format!("Unsupported RESP prefix '{other}'")),
        }
    })
}

/// Pure-Rust RESP2 Redis client for multi-replica queue dispatch and SSE event pub/sub.
#[derive(Debug, Clone)]
pub struct RedisBus {
    endpoint: RedisEndpoint,
    connect_timeout: Duration,
}

impl RedisBus {
    pub fn connect_url(url: &str) -> Result<Self, FabricError> {
        let endpoint = RedisEndpoint::parse(url)?;
        Ok(Self {
            endpoint,
            connect_timeout: Duration::from_secs(5),
        })
    }

    pub fn host_port(&self) -> &str {
        &self.endpoint.host_port
    }

    async fn open_stream(&self) -> Result<BufReader<TcpStream>, FabricError> {
        let stream = tokio::time::timeout(
            self.connect_timeout,
            TcpStream::connect(&self.endpoint.host_port),
        )
        .await
        .map_err(|_| FabricError::BadRequest("Redis connect timeout".to_string()))?
        .map_err(|e| FabricError::BadRequest(format!("Redis connect failed: {e}")))?;

        let mut reader = BufReader::new(stream);
        if let Some(ref pass) = self.endpoint.password {
            let cmd = encode_resp_command(&[b"AUTH", pass.as_bytes()]);
            reader
                .get_mut()
                .write_all(&cmd)
                .await
                .map_err(|e| FabricError::BadRequest(format!("Redis AUTH write failed: {e}")))?;
            let resp = read_resp_value(&mut reader)
                .await
                .map_err(FabricError::BadRequest)?;
            if let RespValue::Error(err) = resp {
                return Err(FabricError::BadRequest(format!("Redis AUTH error: {err}")));
            }
        }
        Ok(reader)
    }

    async fn execute(&self, args: &[&[u8]]) -> Result<RespValue, FabricError> {
        let mut reader = self.open_stream().await?;
        let cmd = encode_resp_command(args);
        reader
            .get_mut()
            .write_all(&cmd)
            .await
            .map_err(|e| FabricError::BadRequest(format!("Redis write failed: {e}")))?;
        let resp = read_resp_value(&mut reader)
            .await
            .map_err(FabricError::BadRequest)?;
        if let RespValue::Error(err) = resp {
            return Err(FabricError::BadRequest(format!("Redis error: {err}")));
        }
        Ok(resp)
    }

    pub async fn ping(&self) -> Result<(), FabricError> {
        let _ = self.execute(&[b"PING"]).await?;
        Ok(())
    }

    pub async fn rpush(&self, key: &str, value: &[u8]) -> Result<(), FabricError> {
        let _ = self.execute(&[b"RPUSH", key.as_bytes(), value]).await?;
        Ok(())
    }

    pub async fn lpop(&self, key: &str) -> Result<Option<Vec<u8>>, FabricError> {
        match self.execute(&[b"LPOP", key.as_bytes()]).await? {
            RespValue::BulkString(val) => Ok(val),
            _ => Ok(None),
        }
    }

    pub async fn blpop(
        &self,
        key: &str,
        timeout_secs: u64,
    ) -> Result<Option<Vec<u8>>, FabricError> {
        let timeout_str = timeout_secs.to_string();
        match self
            .execute(&[b"BLPOP", key.as_bytes(), timeout_str.as_bytes()])
            .await?
        {
            RespValue::Array(Some(mut items)) if items.len() == 2 => match items.pop() {
                Some(RespValue::BulkString(val)) => Ok(val),
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    pub async fn publish(&self, channel: &str, message: &[u8]) -> Result<(), FabricError> {
        let _ = self
            .execute(&[b"PUBLISH", channel.as_bytes(), message])
            .await?;
        Ok(())
    }

    /// Subscribes to a Redis pattern (`PSUBSCRIBE`) and forwards `(channel, payload)` messages.
    pub async fn psubscribe_loop(
        &self,
        pattern: &str,
        tx: mpsc::UnboundedSender<(String, Vec<u8>)>,
    ) -> Result<(), FabricError> {
        let mut reader = self.open_stream().await?;
        let cmd = encode_resp_command(&[b"PSUBSCRIBE", pattern.as_bytes()]);
        reader
            .get_mut()
            .write_all(&cmd)
            .await
            .map_err(|e| FabricError::BadRequest(format!("Redis PSUBSCRIBE write: {e}")))?;

        loop {
            let val = read_resp_value(&mut reader)
                .await
                .map_err(FabricError::BadRequest)?;
            if let RespValue::Array(Some(items)) = val {
                if items.len() == 4 {
                    if let (
                        RespValue::BulkString(Some(kind)),
                        _,
                        RespValue::BulkString(Some(chan)),
                        RespValue::BulkString(Some(payload)),
                    ) = (&items[0], &items[1], &items[2], &items[3])
                    {
                        if kind == b"pmessage" {
                            let chan_str = String::from_utf8_lossy(chan).into_owned();
                            if tx.send((chan_str, payload.clone())).is_err() {
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }
    }
}
