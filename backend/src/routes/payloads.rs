use std::collections::BTreeMap;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::error::AppError;
use crate::security::crypto::sha256_hex;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct FormatQuery {
    pub format: Option<String>,
}

#[derive(Serialize)]
pub struct UploadedFileMeta {
    pub id: Uuid,
    pub namespace: String,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub download_url: String,
    pub created_at: chrono::DateTime<Utc>,
}

pub fn extract_namespace(headers: &HeaderMap) -> String {
    headers
        .get("x-test-namespace")
        .or_else(|| headers.get("x-test-run-id"))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".to_string())
}

pub fn resolve_output_format(headers: &HeaderMap, query_fmt: Option<&str>) -> String {
    if let Some(f) = query_fmt {
        return f.to_lowercase();
    }
    let accept = headers
        .get("accept")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json");
    if accept.contains("application/xml") || accept.contains("text/xml") {
        "xml".to_string()
    } else if accept.contains("text/csv") {
        "csv".to_string()
    } else if accept.contains("text/plain") {
        "text".to_string()
    } else if accept.contains("application/octet-stream") {
        "binary".to_string()
    } else {
        "json".to_string()
    }
}

pub fn json_to_xml_string(root: &str, val: &serde_json::Value) -> String {
    let mut out = String::from(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    out.push('\n');
    write_xml_node(&mut out, root, val);
    out
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn sanitize_tag(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    if cleaned.is_empty() || cleaned.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("field_{cleaned}")
    } else {
        cleaned
    }
}

fn write_xml_node(out: &mut String, tag: &str, val: &serde_json::Value) {
    let tag = sanitize_tag(tag);
    match val {
        serde_json::Value::Null => out.push_str(&format!("<{tag} nil=\"true\"/>")),
        serde_json::Value::Bool(b) => out.push_str(&format!("<{tag}>{b}</{tag}>")),
        serde_json::Value::Number(n) => out.push_str(&format!("<{tag}>{n}</{tag}>")),
        serde_json::Value::String(s) => out.push_str(&format!("<{tag}>{}</{tag}>", escape_xml(s))),
        serde_json::Value::Array(arr) => {
            out.push_str(&format!("<{tag}>"));
            for item in arr {
                write_xml_node(out, "item", item);
            }
            out.push_str(&format!("</{tag}>"));
        }
        serde_json::Value::Object(map) => {
            out.push_str(&format!("<{tag}>"));
            for (k, v) in map {
                write_xml_node(out, k, v);
            }
            out.push_str(&format!("</{tag}>"));
        }
    }
}

pub fn format_response_by_type(
    status: StatusCode,
    format: &str,
    data: &serde_json::Value,
) -> Response {
    match format {
        "xml" => {
            let xml = json_to_xml_string("response", data);
            let mut res = (status, xml).into_response();
            res.headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/xml; charset=utf-8"));
            res
        }
        "text" => {
            let txt = serde_json::to_string_pretty(data).unwrap_or_default();
            let mut res = (status, txt).into_response();
            res.headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
            res
        }
        "csv" => {
            let mut wtr = csv::Writer::from_writer(vec![]);
            let _ = wtr.write_record(["key", "value"]);
            if let Some(obj) = data.as_object() {
                for (k, v) in obj {
                    let val_str = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    let _ = wtr.write_record([k.as_str(), val_str.as_str()]);
                }
            } else {
                let _ = wtr.write_record(["value", &data.to_string()]);
            }
            let csv_bytes = wtr.into_inner().unwrap_or_default();
            let mut res = (status, csv_bytes).into_response();
            res.headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
            res
        }
        "binary" => {
            let bytes = serde_json::to_vec(data).unwrap_or_default();
            let mut res = (status, bytes).into_response();
            res.headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
            res
        }
        _ => (status, Json(data.clone())).into_response(),
    }
}

pub async fn payload_echo(
    method: Method,
    headers: HeaderMap,
    Query(q): Query<FormatQuery>,
    body: Bytes,
) -> Result<Response, AppError> {
    let ct = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();

    let parsed = parse_payload_by_content_type(&ct, &body)?;
    let out_fmt = resolve_output_format(&headers, q.format.as_deref());

    let response_val = serde_json::json!({
        "method": method.as_str(),
        "received_content_type": ct,
        "output_format": out_fmt,
        "size_bytes": body.len(),
        "sha256": sha256_hex(&body),
        "parsed": parsed,
        "timestamp": Utc::now()
    });

    Ok(format_response_by_type(StatusCode::OK, &out_fmt, &response_val))
}

pub fn parse_payload_by_content_type(ct: &str, body: &[u8]) -> Result<serde_json::Value, AppError> {
    if body.is_empty() {
        return Ok(serde_json::Value::Null);
    }

    let ct_lower = ct.to_lowercase();
    if ct_lower.contains("application/json") {
        let val: serde_json::Value = serde_json::from_slice(body)
            .map_err(|e| AppError::BadRequest(format!("Invalid JSON payload: {e}")))?;
        return Ok(val);
    }

    if ct_lower.contains("application/x-ndjson") {
        let text = std::str::from_utf8(body)
            .map_err(|_| AppError::BadRequest("Invalid UTF-8 NDJSON".to_string()))?;
        let mut items = Vec::new();
        for (idx, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let item: serde_json::Value = serde_json::from_str(line)
                .map_err(|e| AppError::BadRequest(format!("Invalid JSON at NDJSON line {}: {e}", idx + 1)))?;
            items.push(item);
        }
        return Ok(serde_json::Value::Array(items));
    }

    if ct_lower.contains("application/xml") || ct_lower.contains("text/xml") {
        let text = std::str::from_utf8(body)
            .map_err(|_| AppError::BadRequest("Invalid UTF-8 XML".to_string()))?;
        return parse_xml_to_json(text);
    }

    if ct_lower.contains("application/x-www-form-urlencoded") {
        let text = std::str::from_utf8(body)
            .map_err(|_| AppError::BadRequest("Invalid UTF-8 form body".to_string()))?;
        let mut map = serde_json::Map::new();
        for pair in text.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let dk = urlencoding::decode(k).unwrap_or_default().into_owned();
                let dv = urlencoding::decode(v).unwrap_or_default().into_owned();
                map.insert(dk, serde_json::Value::String(dv));
            }
        }
        return Ok(serde_json::Value::Object(map));
    }

    if ct_lower.contains("text/") {
        let text = String::from_utf8_lossy(body).into_owned();
        return Ok(serde_json::Value::String(text));
    }

    // Raw binary
    Ok(serde_json::json!({
        "binary_bytes": body.len(),
        "sha256": sha256_hex(body),
        "hex_preview": hex::encode(&body[..body.len().min(64)])
    }))
}

fn parse_xml_to_json(xml_str: &str) -> Result<serde_json::Value, AppError> {
    let mut reader = Reader::from_str(xml_str);
    reader.config_mut().trim_text(true);

    let mut stack: Vec<(String, serde_json::Map<String, serde_json::Value>)> = Vec::new();
    let mut root: Option<serde_json::Value> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let mut map = serde_json::Map::new();
                for attr in e.attributes().flatten() {
                    let ak = format!("@{}", String::from_utf8_lossy(attr.key.as_ref()));
                    let av = String::from_utf8_lossy(&attr.value).into_owned();
                    map.insert(ak, serde_json::Value::String(av));
                }
                stack.push((name, map));
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let mut map = serde_json::Map::new();
                for attr in e.attributes().flatten() {
                    let ak = format!("@{}", String::from_utf8_lossy(attr.key.as_ref()));
                    let av = String::from_utf8_lossy(&attr.value).into_owned();
                    map.insert(ak, serde_json::Value::String(av));
                }
                let node_val = if map.is_empty() {
                    serde_json::Value::Null
                } else {
                    serde_json::Value::Object(map)
                };
                if let Some((_, parent)) = stack.last_mut() {
                    insert_xml_child(parent, &name, node_val);
                } else {
                    let mut r = serde_json::Map::new();
                    r.insert(name, node_val);
                    root = Some(serde_json::Value::Object(r));
                }
            }
            Ok(Event::Text(e)) => {
                let txt = e
                    .unescape()
                    .map_err(|err| AppError::BadRequest(format!("XML unescape error: {err}")))?
                    .into_owned();
                if !txt.is_empty()
                    && let Some((_, curr)) = stack.last_mut()
                {
                    curr.insert("#text".to_string(), serde_json::Value::String(txt));
                }
            }
            Ok(Event::End(_)) => {
                if let Some((name, map)) = stack.pop() {
                    let node_val = if map.len() == 1 && map.contains_key("#text") {
                        map.get("#text").cloned().unwrap_or(serde_json::Value::Null)
                    } else {
                        serde_json::Value::Object(map)
                    };
                    if let Some((_, parent)) = stack.last_mut() {
                        insert_xml_child(parent, &name, node_val);
                    } else {
                        let mut r = serde_json::Map::new();
                        r.insert(name, node_val);
                        root = Some(serde_json::Value::Object(r));
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(AppError::BadRequest(format!("Malformed XML: {e}"))),
            _ => {}
        }
    }

    Ok(root.unwrap_or(serde_json::Value::Null))
}

fn insert_xml_child(
    parent: &mut serde_json::Map<String, serde_json::Value>,
    key: &str,
    val: serde_json::Value,
) {
    match parent.get_mut(key) {
        Some(serde_json::Value::Array(arr)) => arr.push(val),
        Some(existing) => {
            let prev = existing.clone();
            *existing = serde_json::Value::Array(vec![prev, val]);
        }
        None => {
            parent.insert(key.to_string(), val);
        }
    }
}

pub async fn xml_echo(
    headers: HeaderMap,
    Query(q): Query<FormatQuery>,
    body: Bytes,
) -> Result<Response, AppError> {
    let text = std::str::from_utf8(&body)
        .map_err(|_| AppError::BadRequest("XML payload must be valid UTF-8".to_string()))?;
    let parsed = parse_xml_to_json(text)?;
    let out_fmt = resolve_output_format(&headers, q.format.as_deref().or(Some("xml")));
    Ok(format_response_by_type(
        StatusCode::OK,
        &out_fmt,
        &serde_json::json!({
            "xml_parsed": parsed,
            "size_bytes": body.len(),
            "sha256": sha256_hex(&body)
        }),
    ))
}

pub async fn multipart_upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let ns = extract_namespace(&headers);
    let mut fields = BTreeMap::new();
    let mut files = Vec::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart read error: {e}")))?
    {
        let name = field.name().unwrap_or("field").to_string();
        if let Some(filename) = field.file_name().map(|s| s.to_string()) {
            let ct = field
                .content_type()
                .unwrap_or("application/octet-stream")
                .to_string();
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("File read error: {e}")))?;
            let sha = sha256_hex(&data);
            let size = data.len() as i64;

            let row = sqlx::query(
                r#"
                INSERT INTO uploaded_files (namespace, filename, content_type, size_bytes, sha256, data)
                VALUES ($1, $2, $3, $4, $5, $6)
                RETURNING id, created_at
                "#,
            )
            .bind(&ns)
            .bind(&filename)
            .bind(&ct)
            .bind(size)
            .bind(&sha)
            .bind(data.as_ref())
            .fetch_one(&state.db)
            .await?;

            let id: Uuid = row.get("id");
            files.push(UploadedFileMeta {
                id,
                namespace: ns.clone(),
                filename,
                content_type: ct,
                size_bytes: size,
                sha256: sha,
                download_url: format!("/api/v1/files/{id}/download"),
                created_at: row.get("created_at"),
            });
        } else {
            let txt = field
                .text()
                .await
                .map_err(|e| AppError::BadRequest(format!("Field text error: {e}")))?;
            fields.insert(name, txt);
        }
    }

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "namespace": ns,
            "fields": fields,
            "files": files
        })),
    ))
}

pub async fn binary_upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<UploadedFileMeta>), AppError> {
    let ns = extract_namespace(&headers);
    let filename = headers
        .get("x-filename")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("binary-upload.bin")
        .to_string();
    let ct = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();
    let sha = sha256_hex(&body);
    let size = body.len() as i64;

    let row = sqlx::query(
        r#"
        INSERT INTO uploaded_files (namespace, filename, content_type, size_bytes, sha256, data)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, created_at
        "#,
    )
    .bind(&ns)
    .bind(&filename)
    .bind(&ct)
    .bind(size)
    .bind(&sha)
    .bind(body.as_ref())
    .fetch_one(&state.db)
    .await?;

    let id: Uuid = row.get("id");
    Ok((
        StatusCode::CREATED,
        Json(UploadedFileMeta {
            id,
            namespace: ns,
            filename,
            content_type: ct,
            size_bytes: size,
            sha256: sha,
            download_url: format!("/api/v1/files/{id}/download"),
            created_at: row.get("created_at"),
        }),
    ))
}

pub async fn binary_download(Path(kb): Path<usize>) -> Result<Response, AppError> {
    let capped_kb = kb.clamp(1, 10_240);
    let total = capped_kb * 1024;
    let mut data = Vec::with_capacity(total);
    for i in 0..total {
        data.push((i % 251) as u8);
    }
    let sha = sha256_hex(&data);
    let mut res = (StatusCode::OK, data).into_response();
    res.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"testpod-{capped_kb}kb.bin\"")).unwrap(),
    );
    res.headers_mut()
        .insert("x-content-sha256", HeaderValue::from_str(&sha).unwrap());
    Ok(res)
}

pub async fn sample_download(Path(fmt): Path<String>) -> Result<Response, AppError> {
    let (ct, fname, bytes): (&str, &str, Vec<u8>) = match fmt.to_lowercase().as_str() {
        "json" => (
            "application/json",
            "sample-export.json",
            serde_json::to_vec_pretty(&serde_json::json!({
                "service": "TestPod",
                "exported_at": Utc::now(),
                "records": [
                    { "id": 1, "name": "Alpha", "status": "passed" },
                    { "id": 2, "name": "Beta", "status": "running" }
                ]
            }))
            .unwrap(),
        ),
        "csv" => (
            "text/csv",
            "sample-export.csv",
            b"id,name,status,latency_ms\n1,Alpha,passed,14.2\n2,Beta,running,28.9\n".to_vec(),
        ),
        "xml" => (
            "application/xml",
            "sample-export.xml",
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<report><item id=\"1\"><name>Alpha</name><status>passed</status></item></report>\n".to_vec(),
        ),
        "txt" | "text" => (
            "text/plain",
            "sample-report.txt",
            b"TestPod Automated Testing Report\nStatus: OK\nAll checks verified.\n".to_vec(),
        ),
        "bin" | "binary" => (
            "application/octet-stream",
            "sample-payload.bin",
            (0..=255u8).cycle().take(1024).collect(),
        ),
        _ => return Err(AppError::BadRequest("Supported formats: json, csv, xml, txt, bin".to_string())),
    };

    let mut res = (StatusCode::OK, bytes).into_response();
    res.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(ct));
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{fname}\"")).unwrap(),
    );
    Ok(res)
}

pub async fn list_files(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<UploadedFileMeta>>, AppError> {
    let ns = extract_namespace(&headers);
    let rows = sqlx::query(
        "SELECT id, namespace, filename, content_type, size_bytes, sha256, created_at FROM uploaded_files WHERE namespace = $1 ORDER BY created_at DESC LIMIT 100",
    )
    .bind(&ns)
    .fetch_all(&state.db)
    .await?;

    let list = rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            UploadedFileMeta {
                id,
                namespace: r.get("namespace"),
                filename: r.get("filename"),
                content_type: r.get("content_type"),
                size_bytes: r.get("size_bytes"),
                sha256: r.get("sha256"),
                download_url: format!("/api/v1/files/{id}/download"),
                created_at: r.get("created_at"),
            }
        })
        .collect();
    Ok(Json(list))
}

pub async fn download_file(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let row = sqlx::query(
        "SELECT filename, content_type, sha256, data FROM uploaded_files WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("File not found".to_string()))?;

    let filename: String = row.get("filename");
    let ct: String = row.get("content_type");
    let sha: String = row.get("sha256");
    let data: Vec<u8> = row.get("data");

    let mut res = (StatusCode::OK, data).into_response();
    if let Ok(hv) = HeaderValue::from_str(&ct) {
        res.headers_mut().insert(header::CONTENT_TYPE, hv);
    }
    let safe_name = filename.replace('"', "");
    if let Ok(hv) = HeaderValue::from_str(&format!("attachment; filename=\"{safe_name}\"")) {
        res.headers_mut().insert(header::CONTENT_DISPOSITION, hv);
    }
    if let Ok(hv) = HeaderValue::from_str(&sha) {
        res.headers_mut().insert("x-content-sha256", hv);
    }
    Ok(res)
}

pub async fn delete_file(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let res = sqlx::query("DELETE FROM uploaded_files WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("File not found".to_string()));
    }
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_xml_roundtrip_parse_and_serialize() {
        let xml = r#"<order id="42"><item>Keyboard</item><qty>2</qty></order>"#;
        let parsed = parse_xml_to_json(xml).expect("parse xml");
        assert_eq!(parsed["order"]["@id"], "42");
        assert_eq!(parsed["order"]["item"], "Keyboard");
        assert_eq!(parsed["order"]["qty"], "2");

        let rendered = json_to_xml_string("root", &parsed);
        assert!(rendered.contains("<item>Keyboard</item>"));
    }
}
