// [LAYER: INFRASTRUCTURE]
use std::time::Duration;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::mpsc;

use crate::domain::types::FabricError;

#[derive(Clone, PartialEq, Eq)]
pub struct RedisEndpoint {
    pub host_port: String,
    pub password: Option<String>,
}

impl std::fmt::Debug for RedisEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedisEndpoint")
            .field("host_port", &self.host_port)
            .field("password", &self.password.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

impl RedisEndpoint {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        let trimmed = raw.trim();
        if trimmed.contains('\r') || trimmed.contains('\n') {
            return Err(FabricError::BadRequest(
                "Invalid Redis URL: control characters not allowed".to_string(),
            ));
        }
        if trimmed.starts_with("rediss://") {
            return Err(FabricError::BadRequest(
                "rediss:// TLS Redis endpoints are not supported by RESP2 TCP client".to_string(),
            ));
        }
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

const MAX_RESP_LINE_BYTES: u64 = 65_536;

async fn read_crlf_line<R: AsyncBufRead + Unpin>(reader: &mut R) -> Result<String, String> {
    let mut line = String::new();
    let n = reader
        .take(MAX_RESP_LINE_BYTES)
        .read_line(&mut line)
        .await
        .map_err(|e| format!("RESP read error: {e}"))?;
    if n == 0 {
        return Err("RESP EOF".to_string());
    }
    if n as u64 >= MAX_RESP_LINE_BYTES && !line.ends_with('\n') {
        return Err(format!(
            "RESP line exceeds {MAX_RESP_LINE_BYTES}-byte limit"
        ));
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
                let Some(ulen) = parse_resp_len(rest)? else {
                    return Ok(RespValue::BulkString(None));
                };
                if ulen > MAX_RESP_BULK_BYTES {
                    return Err(format!(
                        "RESP bulk length {ulen} exceeds max {MAX_RESP_BULK_BYTES}"
                    ));
                }
                let mut buf = vec![0u8; ulen + 2];
                reader
                    .read_exact(&mut buf)
                    .await
                    .map_err(|e| format!("RESP bulk read error: {e}"))?;
                if &buf[ulen..] != b"\r\n" {
                    return Err("RESP bulk string missing CRLF terminator".to_string());
                }
                buf.truncate(ulen);
                Ok(RespValue::BulkString(Some(buf)))
            }
            "*" => {
                let Some(count) = parse_resp_len(rest)? else {
                    return Ok(RespValue::Array(None));
                };
                if count > MAX_RESP_ARRAY_LEN {
                    return Err(format!(
                        "RESP array length {count} exceeds max {MAX_RESP_ARRAY_LEN}"
                    ));
                }
                let mut items = Vec::with_capacity(count.min(1024));
                for _ in 0..count {
                    items.push(read_resp_value(reader).await?);
                }
                Ok(RespValue::Array(Some(items)))
            }
            other => Err(format!("Unsupported RESP prefix '{other}'")),
        }
    })
}

const MAX_RESP_BULK_BYTES: usize = 16 * 1024 * 1024;
const MAX_RESP_ARRAY_LEN: usize = 65_536;

fn parse_resp_len(rest: &str) -> Result<Option<usize>, String> {
    let len = rest
        .parse::<isize>()
        .map_err(|e| format!("Invalid RESP length '{rest}': {e}"))?;
    if len < 0 {
        return Ok(None);
    }
    Ok(Some(len as usize))
}

/// Pure-Rust RESP2 Redis client for multi-replica queue dispatch, distributed lease locking,
/// atomic CAS state replication, and SSE/cache-invalidation pub/sub.
#[derive(Clone)]
pub struct RedisBus {
    endpoint: RedisEndpoint,
    connect_timeout: Duration,
    async_conn: std::sync::Arc<tokio::sync::Mutex<Option<BufReader<TcpStream>>>>,
    sync_conn: std::sync::Arc<std::sync::Mutex<Option<std::io::BufReader<std::net::TcpStream>>>>,
}

impl std::fmt::Debug for RedisBus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedisBus")
            .field("endpoint", &self.endpoint)
            .field("connect_timeout", &self.connect_timeout)
            .finish()
    }
}

impl RedisBus {
    pub fn connect_url(url: &str) -> Result<Self, FabricError> {
        let endpoint = RedisEndpoint::parse(url)?;
        Ok(Self {
            endpoint,
            connect_timeout: Duration::from_secs(5),
            async_conn: std::sync::Arc::new(tokio::sync::Mutex::new(None)),
            sync_conn: std::sync::Arc::new(std::sync::Mutex::new(None)),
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
        let _ = stream.set_nodelay(true);

        let mut reader = BufReader::new(stream);
        if let Some(ref pass) = self.endpoint.password {
            let cmd = encode_resp_command(&[b"AUTH", pass.as_bytes()]);
            tokio::time::timeout(self.connect_timeout, reader.get_mut().write_all(&cmd))
                .await
                .map_err(|_| FabricError::BadRequest("Redis AUTH write timeout".to_string()))?
                .map_err(|e| FabricError::BadRequest(format!("Redis AUTH write failed: {e}")))?;
            let resp = tokio::time::timeout(self.connect_timeout, read_resp_value(&mut reader))
                .await
                .map_err(|_| FabricError::BadRequest("Redis AUTH read timeout".to_string()))?
                .map_err(FabricError::BadRequest)?;
            if let RespValue::Error(err) = resp {
                return Err(FabricError::BadRequest(format!("Redis AUTH error: {err}")));
            }
        }
        Ok(reader)
    }

    async fn execute(&self, args: &[&[u8]]) -> Result<RespValue, FabricError> {
        let cmd = encode_resp_command(args);
        let mut guard = self.async_conn.lock().await;
        for attempt in 0..2 {
            if guard.is_none() {
                *guard = Some(self.open_stream().await?);
            }
            let Some(reader) = guard.as_mut() else {
                unreachable!();
            };
            let io_res: Result<RespValue, FabricError> = async {
                tokio::time::timeout(self.connect_timeout, reader.get_mut().write_all(&cmd))
                    .await
                    .map_err(|_| FabricError::BadRequest("Redis write timeout".to_string()))?
                    .map_err(|e| FabricError::BadRequest(format!("Redis write failed: {e}")))?;
                tokio::time::timeout(self.connect_timeout, read_resp_value(reader))
                    .await
                    .map_err(|_| FabricError::BadRequest("Redis read timeout".to_string()))?
                    .map_err(FabricError::BadRequest)
            }
            .await;
            match io_res {
                Ok(RespValue::Error(err)) => {
                    return Err(FabricError::BadRequest(format!("Redis error: {err}")));
                }
                Ok(val) => return Ok(val),
                Err(err) => {
                    *guard = None;
                    if attempt == 1 {
                        return Err(err);
                    }
                }
            }
        }
        Err(FabricError::BadRequest("Redis execute failed".to_string()))
    }

    async fn execute_with_read_timeout(
        &self,
        args: &[&[u8]],
        read_timeout: Duration,
    ) -> Result<RespValue, FabricError> {
        let mut reader = self.open_stream().await?;
        let cmd = encode_resp_command(args);
        tokio::time::timeout(self.connect_timeout, reader.get_mut().write_all(&cmd))
            .await
            .map_err(|_| FabricError::BadRequest("Redis write timeout".to_string()))?
            .map_err(|e| FabricError::BadRequest(format!("Redis write failed: {e}")))?;
        let resp = tokio::time::timeout(read_timeout, read_resp_value(&mut reader))
            .await
            .map_err(|_| FabricError::BadRequest("Redis read timeout".to_string()))?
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
        let bounded_secs = timeout_secs.max(1);
        let timeout_str = bounded_secs.to_string();
        let read_timeout =
            Duration::from_secs(bounded_secs.saturating_add(5)).max(self.connect_timeout);
        match self
            .execute_with_read_timeout(
                &[b"BLPOP", key.as_bytes(), timeout_str.as_bytes()],
                read_timeout,
            )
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

    pub async fn set_bytes(&self, key: &str, value: &[u8]) -> Result<(), FabricError> {
        let _ = self.execute(&[b"SET", key.as_bytes(), value]).await?;
        Ok(())
    }

    pub async fn get_bytes(&self, key: &str) -> Result<Option<Vec<u8>>, FabricError> {
        match self.execute(&[b"GET", key.as_bytes()]).await? {
            RespValue::BulkString(val) => Ok(val),
            _ => Ok(None),
        }
    }

    pub async fn del_key(&self, key: &str) -> Result<(), FabricError> {
        let _ = self.execute(&[b"DEL", key.as_bytes()]).await?;
        Ok(())
    }

    pub async fn acquire_lock(
        &self,
        lock_key: &str,
        owner_token: &str,
        ttl_ms: u64,
    ) -> Result<bool, FabricError> {
        let ttl = ttl_ms.to_string();
        let resp = self
            .execute(&[
                b"SET",
                lock_key.as_bytes(),
                owner_token.as_bytes(),
                b"NX",
                b"PX",
                ttl.as_bytes(),
            ])
            .await?;
        Ok(matches!(resp, RespValue::SimpleString(ref s) if s == "OK"))
    }

    pub async fn release_lock(
        &self,
        lock_key: &str,
        owner_token: &str,
    ) -> Result<bool, FabricError> {
        const UNLOCK_LUA: &[u8] =
            b"if redis.call('get',KEYS[1])==ARGV[1] then return redis.call('del',KEYS[1]) else return 0 end";
        let resp = self
            .execute(&[
                b"EVAL",
                UNLOCK_LUA,
                b"1",
                lock_key.as_bytes(),
                owner_token.as_bytes(),
            ])
            .await?;
        Ok(matches!(resp, RespValue::Integer(n) if n > 0))
    }

    fn open_sync_stream(&self) -> Result<std::io::BufReader<std::net::TcpStream>, FabricError> {
        use std::io::Write;
        use std::net::{TcpStream, ToSocketAddrs};

        let sa = self
            .endpoint
            .host_port
            .parse::<std::net::SocketAddr>()
            .ok()
            .or_else(|| {
                self.endpoint
                    .host_port
                    .to_socket_addrs()
                    .ok()
                    .and_then(|mut it| it.next())
            })
            .ok_or_else(|| {
                FabricError::BadRequest(format!(
                    "Redis sync connect failed: unable to resolve {}",
                    self.endpoint.host_port
                ))
            })?;
        let stream = TcpStream::connect_timeout(&sa, self.connect_timeout)
            .map_err(|e| FabricError::BadRequest(format!("Redis sync connect failed: {e}")))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(self.connect_timeout));
        let _ = stream.set_write_timeout(Some(self.connect_timeout));
        let mut reader = std::io::BufReader::new(stream);
        if let Some(ref pass) = self.endpoint.password {
            let auth_cmd = encode_resp_command(&[b"AUTH", pass.as_bytes()]);
            reader
                .get_mut()
                .write_all(&auth_cmd)
                .map_err(|e| FabricError::BadRequest(format!("Redis AUTH write: {e}")))?;
            if let RespValue::Error(err) = read_resp_sync(&mut reader)? {
                return Err(FabricError::BadRequest(format!("Redis AUTH error: {err}")));
            }
        }
        Ok(reader)
    }

    /// Executes a command over a pooled persistent synchronous TCP stream with
    /// automatic single-retry reconnect if a keepalive socket was closed remotely.
    fn execute_sync(&self, args: &[&[u8]]) -> Result<RespValue, FabricError> {
        use std::io::Write;

        let cmd = encode_resp_command(args);
        let mut guard = self
            .sync_conn
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());

        for attempt in 0..2 {
            if guard.is_none() {
                *guard = Some(self.open_sync_stream()?);
            }
            let Some(reader) = guard.as_mut() else {
                unreachable!();
            };
            let io_res = reader
                .get_mut()
                .write_all(&cmd)
                .and_then(|_| reader.get_mut().flush())
                .map_err(|e| FabricError::BadRequest(format!("Redis write failed: {e}")))
                .and_then(|_| read_resp_sync(reader));
            match io_res {
                Ok(RespValue::Error(err)) => {
                    return Err(FabricError::BadRequest(format!("Redis error: {err}")));
                }
                Ok(val) => return Ok(val),
                Err(err) => {
                    *guard = None;
                    if attempt == 1 {
                        return Err(err);
                    }
                }
            }
        }
        Err(FabricError::BadRequest(
            "Redis sync command exhausted retries".to_string(),
        ))
    }

    /// Atomically checks `ver_key == expected_ver` (or missing when `expected_ver == 0`),
    /// writes `state_key`, updates `ver_key` to `next_ver`, and publishes on `channel`
    /// inside a single Lua `EVAL` round-trip. Returns `Ok(true)` if committed or
    /// `Ok(false)` on version conflict.
    #[allow(clippy::too_many_arguments)]
    pub fn cas_publish_state_sync(
        &self,
        state_key: &str,
        ver_key: &str,
        expected_ver: u64,
        next_ver: u64,
        state_bytes: &[u8],
        channel: &str,
        event_payload: &[u8],
    ) -> Result<bool, FabricError> {
        const CAS_PUBLISH_LUA: &[u8] = b"local cur=tonumber(redis.call('get',KEYS[2]) or '0') if cur~=tonumber(ARGV[1]) then return 0 end redis.call('set',KEYS[1],ARGV[3]) redis.call('set',KEYS[2],ARGV[2]) redis.call('publish',KEYS[3],ARGV[4]) return 1";
        let exp = expected_ver.to_string();
        let next = next_ver.to_string();
        let resp = self.execute_sync(&[
            b"EVAL",
            CAS_PUBLISH_LUA,
            b"3",
            state_key.as_bytes(),
            ver_key.as_bytes(),
            channel.as_bytes(),
            exp.as_bytes(),
            next.as_bytes(),
            state_bytes,
            event_payload,
        ])?;
        Ok(matches!(resp, RespValue::Integer(n) if n > 0))
    }

    pub fn del_and_publish_sync(
        &self,
        keys: &[&str],
        channel: &str,
        event_payload: &[u8],
    ) -> Result<(), FabricError> {
        if !keys.is_empty() {
            let mut args: Vec<&[u8]> = Vec::with_capacity(1 + keys.len());
            args.push(b"DEL");
            for k in keys {
                args.push(k.as_bytes());
            }
            let _ = self.execute_sync(&args)?;
        }
        self.publish_sync(channel, event_payload)
    }

    pub fn set_bytes_sync(&self, key: &str, value: &[u8]) -> Result<(), FabricError> {
        let _ = self.execute_sync(&[b"SET", key.as_bytes(), value])?;
        Ok(())
    }

    pub fn get_bytes_sync(&self, key: &str) -> Result<Option<Vec<u8>>, FabricError> {
        match self.execute_sync(&[b"GET", key.as_bytes()])? {
            RespValue::BulkString(val) => Ok(val),
            _ => Ok(None),
        }
    }

    pub fn del_key_sync(&self, key: &str) -> Result<(), FabricError> {
        let _ = self.execute_sync(&[b"DEL", key.as_bytes()])?;
        Ok(())
    }

    pub fn publish_sync(&self, channel: &str, message: &[u8]) -> Result<(), FabricError> {
        let _ = self.execute_sync(&[b"PUBLISH", channel.as_bytes(), message])?;
        Ok(())
    }

    pub fn acquire_lock_sync(
        &self,
        lock_key: &str,
        owner_token: &str,
        ttl_ms: u64,
    ) -> Result<bool, FabricError> {
        let ttl = ttl_ms.to_string();
        let resp = self.execute_sync(&[
            b"SET",
            lock_key.as_bytes(),
            owner_token.as_bytes(),
            b"NX",
            b"PX",
            ttl.as_bytes(),
        ])?;
        Ok(matches!(resp, RespValue::SimpleString(ref s) if s == "OK"))
    }

    pub fn release_lock_sync(
        &self,
        lock_key: &str,
        owner_token: &str,
    ) -> Result<bool, FabricError> {
        const UNLOCK_LUA: &[u8] =
            b"if redis.call('get',KEYS[1])==ARGV[1] then return redis.call('del',KEYS[1]) else return 0 end";
        let resp = self.execute_sync(&[
            b"EVAL",
            UNLOCK_LUA,
            b"1",
            lock_key.as_bytes(),
            owner_token.as_bytes(),
        ])?;
        Ok(matches!(resp, RespValue::Integer(n) if n > 0))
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
            let val =
                match tokio::time::timeout(Duration::from_secs(30), read_resp_value(&mut reader))
                    .await
                {
                    Ok(res) => res.map_err(FabricError::BadRequest)?,
                    Err(_) => {
                        let ping = encode_resp_command(&[b"PING"]);
                        tokio::time::timeout(
                            self.connect_timeout,
                            reader.get_mut().write_all(&ping),
                        )
                        .await
                        .map_err(|_| {
                            FabricError::BadRequest("Redis pubsub PING write timeout".to_string())
                        })?
                        .map_err(|e| {
                            FabricError::BadRequest(format!("Redis pubsub PING write: {e}"))
                        })?;
                        tokio::time::timeout(self.connect_timeout, read_resp_value(&mut reader))
                            .await
                            .map_err(|_| {
                                FabricError::BadRequest(
                                    "Redis pubsub PING read timeout".to_string(),
                                )
                            })?
                            .map_err(FabricError::BadRequest)?
                    }
                };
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

fn read_resp_sync<R: std::io::BufRead>(reader: &mut R) -> Result<RespValue, FabricError> {
    let mut line = String::new();
    let n = reader
        .read_line(&mut line)
        .map_err(|e| FabricError::BadRequest(format!("RESP sync read: {e}")))?;
    if n == 0 {
        return Err(FabricError::BadRequest("RESP sync EOF".to_string()));
    }
    while line.ends_with('\n') || line.ends_with('\r') {
        line.pop();
    }
    let (prefix, rest) = line
        .split_at_checked(1)
        .ok_or_else(|| FabricError::BadRequest("Empty RESP line".to_string()))?;
    match prefix {
        "+" => Ok(RespValue::SimpleString(rest.to_string())),
        "-" => Ok(RespValue::Error(rest.to_string())),
        ":" => rest
            .parse::<i64>()
            .map(RespValue::Integer)
            .map_err(|e| FabricError::BadRequest(format!("Invalid RESP int: {e}"))),
        "$" => {
            let len = rest
                .parse::<isize>()
                .map_err(|e| FabricError::BadRequest(format!("Invalid RESP len: {e}")))?;
            if len < 0 {
                return Ok(RespValue::BulkString(None));
            }
            let ulen = len as usize;
            if ulen > MAX_RESP_BULK_BYTES {
                return Err(FabricError::BadRequest(format!(
                    "RESP bulk length {ulen} exceeds max {MAX_RESP_BULK_BYTES}"
                )));
            }
            let mut buf = vec![0u8; ulen + 2];
            reader
                .read_exact(&mut buf)
                .map_err(|e| FabricError::BadRequest(format!("RESP sync bulk read: {e}")))?;
            if &buf[ulen..] != b"\r\n" {
                return Err(FabricError::BadRequest(
                    "RESP bulk string missing CRLF terminator".to_string(),
                ));
            }
            buf.truncate(ulen);
            Ok(RespValue::BulkString(Some(buf)))
        }
        "*" => {
            let count = rest
                .parse::<isize>()
                .map_err(|e| FabricError::BadRequest(format!("Invalid RESP array len: {e}")))?;
            if count < 0 {
                return Ok(RespValue::Array(None));
            }
            let ucount = count as usize;
            if ucount > MAX_RESP_ARRAY_LEN {
                return Err(FabricError::BadRequest(format!(
                    "RESP array length {ucount} exceeds max {MAX_RESP_ARRAY_LEN}"
                )));
            }
            let mut items = Vec::with_capacity(ucount.min(1024));
            for _ in 0..ucount {
                items.push(read_resp_sync(reader)?);
            }
            Ok(RespValue::Array(Some(items)))
        }
        other => Err(FabricError::BadRequest(format!(
            "Unsupported RESP prefix '{other}'"
        ))),
    }
}
