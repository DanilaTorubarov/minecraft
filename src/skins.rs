//! Player skins.

use crate::*;

pub(crate) const MAX_SKIN_BYTES: usize = 256 * 1024;
const SKIN_PROXY_TTL: std::time::Duration = std::time::Duration::from_secs(24 * 3600);
const SKIN_PROXY_MAX_ENTRIES: usize = 512;

static SKIN_PROXY_CACHE: std::sync::LazyLock<
    tokio::sync::RwLock<std::collections::HashMap<String, (Vec<u8>, std::time::Instant)>>,
> = std::sync::LazyLock::new(|| tokio::sync::RwLock::new(std::collections::HashMap::new()));

pub(crate) fn is_valid_texture_hash(hash: &str) -> bool {
    (32..=64).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

async fn proxy_skin_image(cache_key: String, upstream_url: String) -> Result<Response, StatusCode> {
    let now = std::time::Instant::now();
    {
        let cache = SKIN_PROXY_CACHE.read().await;
        if let Some((bytes, expires_at)) = cache.get(&cache_key)
            && *expires_at > now
        {
            return Ok((
                [
                    (header::CONTENT_TYPE, "image/png"),
                    (header::CACHE_CONTROL, "public, max-age=86400"),
                ],
                bytes.clone(),
            )
                .into_response());
        }
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .user_agent("OasisAeroPanel/1.0")
        .build()
        .map_err(|_| StatusCode::BAD_GATEWAY)?;

    let resp = client
        .get(&upstream_url)
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    if !resp.status().is_success() {
        return Err(StatusCode::NOT_FOUND);
    }
    let bytes = resp.bytes().await.map_err(|_| StatusCode::BAD_GATEWAY)?;
    if bytes.is_empty() || bytes.len() > MAX_SKIN_BYTES {
        return Err(StatusCode::BAD_GATEWAY);
    }
    // Verify PNG magic signature before caching/serving.
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Err(StatusCode::BAD_GATEWAY);
    }
    let vec = bytes.to_vec();
    {
        let mut cache = SKIN_PROXY_CACHE.write().await;
        if cache.len() >= SKIN_PROXY_MAX_ENTRIES {
            cache.retain(|_, (_, exp)| *exp > now);
            if cache.len() >= SKIN_PROXY_MAX_ENTRIES {
                cache.clear();
            }
        }
        cache.insert(cache_key, (vec.clone(), now + SKIN_PROXY_TTL));
    }

    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        vec,
    )
        .into_response())
}

pub(crate) async fn proxy_skin_head(Path(hash): Path<String>) -> Result<Response, StatusCode> {
    let hash = hash.trim().to_ascii_lowercase();
    if !is_valid_texture_hash(&hash) {
        return Err(StatusCode::BAD_REQUEST);
    }
    proxy_skin_image(
        format!("head:{hash}"),
        format!("https://mc-heads.net/avatar/{hash}/64"),
    )
    .await
}

pub(crate) async fn proxy_skin_texture(Path(hash): Path<String>) -> Result<Response, StatusCode> {
    let hash = hash.trim().to_ascii_lowercase();
    if !is_valid_texture_hash(&hash) {
        return Err(StatusCode::BAD_REQUEST);
    }
    proxy_skin_image(
        format!("tex:{hash}"),
        format!("https://textures.minecraft.net/texture/{hash}"),
    )
    .await
}

pub(crate) async fn owns_player(pool: &sqlx::PgPool, user_id: i64, uuid: &str) -> Result<(), StatusCode> {
    if !is_uuid(uuid) { return Err(StatusCode::BAD_REQUEST); }
    let found: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM minecraft_accounts WHERE user_id=$1 AND uuid=$2)")
        .bind(user_id).bind(uuid).fetch_one(pool).await.map_err(|e| internal_error(e))?;
    if found { Ok(()) } else { Err(StatusCode::NOT_FOUND) }
}

#[derive(serde::Serialize)]
pub(crate) struct SkinView {
    pub(crate) texture_hash: Option<String>,
    pub(crate) model: String,
    pub(crate) observed_at: Option<String>,
    pub(crate) upload: Option<SkinUploadView>,
}
#[derive(serde::Serialize)]
pub(crate) struct SkinUploadView { pub(crate) status: String, pub(crate) error: Option<String> }

pub(crate) async fn player_skin(
    State(pool): State<sqlx::PgPool>, SessionUser { user_id }: SessionUser, Path(uuid): Path<String>,
) -> Result<impl IntoResponse, StatusCode> {
    let uuid = uuid.to_lowercase();
    owns_player(&pool, user_id, &uuid).await?;
    let row = sqlx::query("SELECT s.texture_hash, COALESCE(s.model,'classic') AS model, s.observed_at::text AS observed_at, u.status, u.error
        FROM minecraft_accounts ma LEFT JOIN player_skins s ON s.uuid=ma.uuid LEFT JOIN skin_uploads u ON u.uuid=ma.uuid
        WHERE ma.user_id=$1 AND ma.uuid=$2")
        .bind(user_id).bind(&uuid).fetch_optional(&pool).await.map_err(|e| internal_error(e))?
        .ok_or(StatusCode::NOT_FOUND)?;
    let status: Option<String> = row.get("status");
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(SkinView {
        texture_hash: row.get("texture_hash"), model: row.get("model"), observed_at: row.get("observed_at"),
        upload: status.map(|status| SkinUploadView { status, error: row.get("error") }),
    })))
}

/// Decode the complete PNG under a strict pixel budget; strip metadata before
/// sending it to the signing service. A forged header alone is never sufficient.
pub(crate) fn clean_skin_png(bytes: &[u8]) -> Result<Vec<u8>, StatusCode> {
    if bytes.is_empty() || bytes.len() > MAX_SKIN_BYTES { return Err(StatusCode::BAD_REQUEST); }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: 128 * 1024 });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| StatusCode::BAD_REQUEST)?;
    if reader.info().width != 64 || ![32,64].contains(&reader.info().height) || reader.info().animation_control.is_some() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut buffer = vec![0; reader.output_buffer_size().ok_or(StatusCode::BAD_REQUEST)?];
    let frame = reader.next_frame(&mut buffer).map_err(|_| StatusCode::BAD_REQUEST)?;
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, frame.width, frame.height);
        encoder.set_color(frame.color_type);
        encoder.set_depth(frame.bit_depth);
        let mut writer = encoder.write_header().map_err(|e| internal_error(e))?;
        writer.write_image_data(&buffer[..frame.buffer_size()]).map_err(|e| internal_error(e))?;
    }
    Ok(output)
}

pub(crate) async fn upload_player_skin(
    State(pool): State<sqlx::PgPool>, SessionUser { user_id }: SessionUser, Path(uuid): Path<String>,
    headers: HeaderMap, mut multipart: axum::extract::Multipart,
) -> Result<impl IntoResponse, StatusCode> {
    // A same-origin browser request must carry this non-simple header. Cross-site
    // forms cannot set it, and the API deliberately provides no CORS permission.
    if headers.get("x-player-skin").and_then(|v| v.to_str().ok()) != Some("upload") { return Err(StatusCode::BAD_REQUEST); }
    let uuid = uuid.to_lowercase();
    live::note("skin", Audience::Player(uuid.clone()));
    owns_player(&pool, user_id, &uuid).await?;
    let mut image = None;
    let mut model = None;
    while let Some(field) = multipart.next_field().await.map_err(|_| StatusCode::BAD_REQUEST)? {
        match field.name() {
            Some("file") if image.is_none() => {
                let bytes = field.bytes().await.map_err(|_| StatusCode::BAD_REQUEST)?;
                image = Some(clean_skin_png(&bytes)?);
            }
            Some("model") if model.is_none() => { model = Some(field.text().await.map_err(|_| StatusCode::BAD_REQUEST)?); }
            _ => return Err(StatusCode::BAD_REQUEST),
        }
    }
    let image = image.ok_or(StatusCode::BAD_REQUEST)?;
    let model = model.filter(|v| matches!(v.as_str(), "classic" | "slim")).ok_or(StatusCode::BAD_REQUEST)?;
    let mut random = [0u8; 24];
    getrandom::fill(&mut random).map_err(|e| internal_error(e))?;
    // Serialize uploads/unlinking on the ownership row, then recheck ownership.
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let owner = sqlx::query("SELECT uuid FROM minecraft_accounts WHERE user_id=$1 AND uuid=$2 FOR UPDATE")
        .bind(user_id).bind(&uuid).fetch_optional(&mut *tx).await.map_err(|e| internal_error(e))?;
    if owner.is_none() { return Err(StatusCode::NOT_FOUND); }
    let previous = sqlx::query("SELECT status, created_at > NOW()-INTERVAL '30 seconds' AS recent FROM skin_uploads WHERE uuid=$1")
        .bind(&uuid).fetch_optional(&mut *tx).await.map_err(|e| internal_error(e))?;
    if let Some(row) = previous {
        let status: String = row.get("status");
        if matches!(status.as_str(), "queued" | "signing" | "ready") { return Err(StatusCode::CONFLICT); }
        if row.get::<bool, _>("recent") { return Err(StatusCode::TOO_MANY_REQUESTS); }
    }
    sqlx::query("INSERT INTO skin_uploads(uuid,request_id,png,model,status) VALUES($1,$2,$3,$4,'queued')
        ON CONFLICT(uuid) DO UPDATE SET request_id=EXCLUDED.request_id,png=EXCLUDED.png,model=EXCLUDED.model,
        job_id=NULL,status='queued',value=NULL,signature=NULL,error=NULL,created_at=NOW(),updated_at=NOW()")
        .bind(uuid).bind(hex::encode(random)).bind(image).bind(model).execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok((StatusCode::ACCEPTED, [(header::CACHE_CONTROL, "no-store")]))
}

pub(crate) fn valid_texture_hash(hash: &str) -> bool {
    (32..=64).contains(&hash.len()) && hash.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub(crate) fn texture_from_property(value: &str) -> Option<(String, String)> {
    use base64::Engine;
    if value.len() > 16384 { return None; }
    let decoded = base64::engine::general_purpose::STANDARD.decode(value).ok()?;
    let profile: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    let skin = &profile["textures"]["SKIN"];
    let url = skin["url"].as_str()?;
    let hash = url.strip_prefix("https://textures.minecraft.net/texture/")
        .or_else(|| url.strip_prefix("http://textures.minecraft.net/texture/"))?;
    if !valid_texture_hash(hash) { return None; }
    let model = if skin["metadata"]["model"].as_str() == Some("slim") { "slim" } else { "classic" };
    Some((hash.to_owned(), model.to_owned()))
}

pub(crate) async fn skin_signing_worker(pool: sqlx::PgPool) {
    let Ok(client) = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none()).user_agent("MinecraftPanel/1.0 (player skin upload)").build() else { return; };
    loop {
        if let Err(error) = process_skin_upload(&pool, &client).await { eprintln!("Skin upload worker: {error}"); }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
}

pub(crate) async fn process_skin_upload(pool: &sqlx::PgPool, client: &reqwest::Client) -> Result<(), sqlx::Error> {
    // Requests survive an app restart. Only one worker owns the signing queue
    // across app replicas; a lost HTTP response can safely re-submit the PNG.
    let mut connection = pool.acquire().await?;
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock(783491)").fetch_one(&mut *connection).await?;
    if !locked { return Ok(()); }
    let result = process_skin_upload_locked(pool, client).await;
    sqlx::query("SELECT pg_advisory_unlock(783491)").execute(&mut *connection).await?;
    result
}

/// A service error page must not turn into an unbounded in-memory JSON body.
pub(crate) async fn skin_provider_json(mut response: reqwest::Response) -> Option<serde_json::Value> {
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if bytes.len() + chunk.len() <= 128 * 1024 => bytes.extend_from_slice(&chunk),
            Ok(None) => break,
            _ => return None,
        }
    }
    serde_json::from_slice(&bytes).ok()
}

pub(crate) async fn process_skin_upload_locked(pool: &sqlx::PgPool, client: &reqwest::Client) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skin_uploads SET status='failed',png=NULL,error='Skin signing timed out. Please upload again.',updated_at=NOW()
        WHERE status IN ('queued','signing') AND created_at < NOW()-INTERVAL '10 minutes'").execute(pool).await?;
    let Some(row) = sqlx::query("SELECT * FROM skin_uploads WHERE status IN ('queued','signing') AND updated_at <= NOW() ORDER BY updated_at LIMIT 1").fetch_optional(pool).await? else { return Ok(()); };
    let request_id: String = row.get("request_id");
    sqlx::query("UPDATE skin_uploads SET updated_at=NOW()+INTERVAL '15 seconds' WHERE request_id=$1")
        .bind(&request_id).execute(pool).await?;
    let job_id: Option<String> = row.get("job_id");
    let key = std::env::var("MINESKIN_API_KEY").unwrap_or_default();
    let request = if let Some(job_id) = job_id {
        if job_id.is_empty() || !job_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return Ok(()); }
        client.get(format!("https://api.mineskin.org/v2/queue/{job_id}"))
    } else {
        let png: Vec<u8> = row.get("png");
        let model: String = row.get("model");
        let part = reqwest::multipart::Part::bytes(png).file_name("skin.png").mime_str("image/png").expect("constant PNG type");
        client.post("https://api.mineskin.org/v2/queue").multipart(reqwest::multipart::Form::new()
            .part("file", part).text("variant", model).text("visibility", "unlisted"))
    };
    let request = if key.trim().is_empty() { request } else { request.bearer_auth(key.trim()) };
    let Ok(response) = request.send().await else { return Ok(()); };
    let status = response.status();
    if status.as_u16() == 429 {
        let delay = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<i32>().ok()).unwrap_or(60).clamp(15, 600);
        sqlx::query("UPDATE skin_uploads SET updated_at=NOW()+make_interval(secs => $2::double precision) WHERE request_id=$1")
            .bind(&request_id).bind(delay as f64).execute(pool).await?;
        return Ok(());
    }
    if status.is_server_error() { return Ok(()); }
    let Some(data) = skin_provider_json(response).await else { return Ok(()); };
    if !status.is_success() || data["success"] == false || data["job"]["status"] == "failed" {
        sqlx::query("UPDATE skin_uploads SET status='failed',png=NULL,error='The skin service could not process this image. Please try again.',updated_at=NOW() WHERE request_id=$1")
            .bind(&request_id).execute(pool).await?;
            live::note("skin", Audience::Everyone);
        return Ok(());
    }
    // Completed queue responses normally include the signed property. A result
    // ID without it is fetched from the skin endpoint on the next iteration.
    let mut data = data;
    if !data["skin"].is_object() && data["job"]["status"] == "completed" {
        if let Some(id) = data["job"]["result"].as_str().filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
            let mut request = client.get(format!("https://api.mineskin.org/v2/skins/{id}"));
            if !key.trim().is_empty() { request = request.bearer_auth(key.trim()); }
            if let Ok(response) = request.send().await {
                if response.status().is_success() {
                    if let Some(result) = skin_provider_json(response).await { data = result; }
                }
            }
        }
    }
    let value = data["skin"]["texture"]["data"]["value"].as_str();
    let signature = data["skin"]["texture"]["data"]["signature"].as_str();
    if let (Some(value), Some(signature)) = (value, signature) {
        if texture_from_property(value).is_some() && !signature.is_empty() && signature.len() <= 8192 {
            sqlx::query("UPDATE skin_uploads SET status='ready',value=$2,signature=$3,png=NULL,error=NULL,updated_at=NOW() WHERE request_id=$1")
                .bind(&request_id).bind(value).bind(signature).execute(pool).await?;
            live::note("skin", Audience::Everyone);
            return Ok(());
        }
    }
    if let Some(id) = data["job"]["id"].as_str().filter(|id| !id.is_empty() && id.len() <= 128 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
        sqlx::query("UPDATE skin_uploads SET status='signing',job_id=$2,updated_at=NOW() WHERE request_id=$1")
            .bind(&request_id).bind(id).execute(pool).await?;
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub(crate) struct SkinSyncTask { pub(crate) uuid: String, pub(crate) username: String, pub(crate) request_id: Option<String>, pub(crate) value: Option<String>, pub(crate) signature: Option<String> }

pub(crate) async fn sync_player_skins(State(pool): State<sqlx::PgPool>, headers: HeaderMap) -> Result<Json<Vec<SkinSyncTask>>, StatusCode> {
    require_service_token(&headers)?;
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    let rows = sqlx::query("SELECT ma.uuid,ma.username,u.request_id,u.value,u.signature FROM minecraft_accounts ma
        LEFT JOIN player_skins s ON s.uuid=ma.uuid LEFT JOIN skin_uploads u ON u.uuid=ma.uuid AND u.status='ready'
        ORDER BY s.checked_at NULLS FIRST, ma.uuid LIMIT 25 FOR UPDATE OF ma SKIP LOCKED")
        .fetch_all(&mut *tx).await.map_err(|e| internal_error(e))?;
    let mut tasks = Vec::new();
    for row in rows {
        let uuid: String = row.get("uuid");
        sqlx::query("INSERT INTO player_skins(uuid,checked_at) VALUES($1,NOW()) ON CONFLICT(uuid) DO UPDATE SET checked_at=NOW()")
            .bind(&uuid).execute(&mut *tx).await.map_err(|e| internal_error(e))?;
        tasks.push(SkinSyncTask { uuid, username: row.get("username"), request_id: row.get("request_id"), value: row.get("value"), signature: row.get("signature") });
    }
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(Json(tasks))
}

#[derive(serde::Deserialize)]
pub(crate) struct SkinReport { pub(crate) uuid: String, pub(crate) value: Option<String>, pub(crate) request_id: Option<String> }

pub(crate) async fn report_player_skin(State(pool): State<sqlx::PgPool>, headers: HeaderMap, Json(report): Json<SkinReport>) -> Result<StatusCode, StatusCode> {
    require_service_token(&headers)?;
    let uuid = report.uuid.to_lowercase();
    if !is_uuid(&uuid) { return Err(StatusCode::BAD_REQUEST); }
    live::note("skin", Audience::Player(uuid.clone()));
    let texture = match report.value.as_deref() {
        Some(value) => Some(texture_from_property(value).ok_or(StatusCode::BAD_REQUEST)?),
        None => None,
    };
    let mut tx = pool.begin().await.map_err(|e| internal_error(e))?;
    // Do not let an old acknowledgement turn a newer upload into "saved".
    if let Some(request_id) = report.request_id {
        let updated = sqlx::query("UPDATE skin_uploads SET status='saved',updated_at=NOW() WHERE uuid=$1 AND request_id=$2 AND status IN ('ready','saved') AND value=$3")
            .bind(&uuid).bind(request_id).bind(&report.value).execute(&mut *tx).await.map_err(|e| internal_error(e))?;
        if updated.rows_affected() == 0 { return Err(StatusCode::CONFLICT); }
    }
    // An empty report means "observed nothing right now", not "this player has no skin".
    // Floodgate/Bedrock textures only exist on a live player's profile, so a report made
    // while the player is offline carries no value; keeping the last observation is what
    // makes a Bedrock skin (and any lookup that failed) survive a logout.
    sqlx::query("INSERT INTO player_skins(uuid,texture_hash,model,observed_at,checked_at) VALUES($1,$2,$3,NOW(),NOW())
        ON CONFLICT(uuid) DO UPDATE SET
            texture_hash=CASE WHEN EXCLUDED.texture_hash IS NULL THEN player_skins.texture_hash ELSE EXCLUDED.texture_hash END,
            model=CASE WHEN EXCLUDED.texture_hash IS NULL THEN player_skins.model ELSE EXCLUDED.model END,
            observed_at=CASE WHEN EXCLUDED.texture_hash IS NULL THEN player_skins.observed_at ELSE NOW() END,
            checked_at=NOW()")
        .bind(uuid).bind(texture.as_ref().map(|(hash,_)| hash)).bind(texture.map(|(_,model)| model).unwrap_or_else(|| "classic".to_owned()))
        .execute(&mut *tx).await.map_err(|e| internal_error(e))?;
    tx.commit().await.map_err(|e| internal_error(e))?;
    Ok(StatusCode::NO_CONTENT)
}
