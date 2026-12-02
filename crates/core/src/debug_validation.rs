//! Validate durable debug records at every write/import boundary. This checks
//! shape, string bounds, URL policy and bounded raster decoding.
use super::*;
use base64::Engine;

pub(crate) fn validate_debug_record(run: &Value) -> Result<()> {
    if !run.is_object() {
        return Err(err("validation", "Debug record must be an object"));
    }
    // Count encoded JSON before image decoding without allocating a copy.
    let mut budget = JsonBudget {
        remaining: 32 * 1024 * 1024,
    };
    serde_json::to_writer(&mut budget, run)
        .map_err(|_| err("validation", "Debug record exceeds 32 MiB"))?;
    for field in ["id", "prompt_id"] {
        bounded_string(run, field, 200, true)?;
    }
    normalize_timestamp(required(run, "created_at")?)?;
    bounded_string(run, "rendered", 4_000_000, false)?;
    if let Some(v) = run.get("prompt_revision") {
        if v.as_i64().is_none_or(|n| n < 1) {
            return Err(err("validation", "Debug prompt_revision must be positive"));
        }
    }
    if let Some(v) = run.get("elapsed_ms") {
        if v.as_u64().is_none() {
            return Err(err(
                "validation",
                "Debug elapsed_ms must be nonnegative integer",
            ));
        }
    }
    for field in ["parameters", "input"] {
        if let Some(v) = run.get(field) {
            if !v.is_object() {
                return Err(err(
                    "validation",
                    format!("Debug {field} must be an object"),
                ));
            }
        }
    }
    let error = match run.get("error") {
        None | Some(Value::Null) => false,
        Some(v) => {
            if !v.is_object() {
                return Err(err("validation", "Debug error must be an object"));
            }
            bounded_string(v, "code", 256, true)?;
            bounded_string(v, "message", 16_384, false)?;
            true
        }
    };
    let mode = required(run, "mode")?;
    if mode != "preview" && mode != "provider" {
        return Err(err("validation", "Unknown debug mode"));
    }
    if let Some(kind) = run.get("kind") {
        if kind.as_str().is_none_or(|s| s != "text" && s != "image") {
            return Err(err("validation", "Debug kind must be text or image"));
        }
    }
    let result = run.get("result");
    if mode == "provider" {
        required(run, "kind")?;
        if run.get("prompt_revision").is_none() {
            return Err(err("validation", "Provider debug revision is required"));
        }
        if result.is_none() {
            return Err(err("validation", "Provider debug result is required"));
        }
    }
    if let Some(result) = result {
        if !result.is_object() {
            return Err(err("validation", "Debug result must be an object"));
        }
        if result.get("model").is_some() {
            bounded_string(result, "model", 500, false)?;
        }
        if result.get("text").is_some() {
            bounded_string(result, "text", 4_000_000, false)?;
        }
        if let Some(kind) = result.get("kind") {
            if kind.as_str().is_none_or(|s| s != "text" && s != "image")
                || run.get("kind").is_some_and(|root| root != kind)
            {
                return Err(err("validation", "Result kind must match debug kind"));
            }
        }
        if let Some(images) = result.get("images") {
            let images = images
                .as_array()
                .filter(|v| !v.is_empty() && v.len() <= 4)
                .ok_or_else(|| {
                    err(
                        "validation",
                        "Image results must be an array of one to four images",
                    )
                })?;
            for image in images {
                validate_image(image)?;
            }
        }
        if mode == "provider" && !error {
            match run["kind"].as_str() {
                Some("text") => {
                    bounded_string(result, "text", 4_000_000, true)?;
                    if result.get("images").is_some() {
                        return Err(err("validation", "Text result cannot contain images"));
                    }
                }
                Some("image") => {
                    if result.get("images").is_none() {
                        return Err(err("validation", "Image result requires images"));
                    }
                    if result.get("text").is_some() {
                        return Err(err("validation", "Image result cannot contain text"));
                    }
                }
                _ => return Err(err("validation", "Provider debug kind is required")),
            }
        }
    }
    Ok(())
}
fn bounded_string<'a>(object: &'a Value, key: &str, max: usize, nonempty: bool) -> Result<&'a str> {
    let value = string(object, key)?;
    if value.len() > max || (nonempty && value.trim().is_empty()) {
        return Err(err(
            "validation",
            format!("Debug {key} is empty or exceeds its size limit"),
        ));
    }
    Ok(value)
}
fn validate_image(image: &Value) -> Result<()> {
    if !image.is_object() {
        return Err(err("validation", "Every image result must be an object"));
    }
    match (image.get("base64"), image.get("url")) {
        (Some(data), None) => {
            let data = data
                .as_str()
                .ok_or_else(|| err("validation", "Image base64 must be a string"))?;
            if data.is_empty() || data.len() > 24 * 1024 * 1024 || data.len() % 4 != 0 {
                return Err(err(
                    "validation",
                    "Image base64 is empty, oversized or malformed",
                ));
            }
            let padding = data.bytes().rev().take_while(|b| *b == b'=').count();
            if padding > 2
                || !data.as_bytes()[..data.len() - padding]
                    .iter()
                    .all(|c| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/')
            {
                return Err(err("validation", "Malformed image base64"));
            }
            let mime = required(image, "mimeType")?;
            if !matches!(mime, "image/png" | "image/jpeg" | "image/webp") {
                return Err(err("validation", "Image MIME must be PNG, JPEG or WebP"));
            }
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| err("validation", "Image base64 is invalid"))?;
            let format = image::guess_format(&bytes)
                .map_err(|_| err("validation", "Unknown raster image format"))?;
            let actual_mime = match format {
                image::ImageFormat::Png => "image/png",
                image::ImageFormat::Jpeg => "image/jpeg",
                image::ImageFormat::WebP => "image/webp",
                _ => {
                    return Err(err(
                        "validation",
                        "Only PNG, JPEG and WebP raster images are allowed",
                    ))
                }
            };
            if mime != actual_mime {
                return Err(err("validation", "Image MIME does not match its data"));
            }
            let mut reader = image::ImageReader::with_format(std::io::Cursor::new(&bytes), format);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(8192);
            limits.max_image_height = Some(8192);
            limits.max_alloc = Some(128 * 1024 * 1024);
            reader.limits(limits);
            let decoded = reader.decode().map_err(|_| {
                err(
                    "validation",
                    "Image is corrupt or exceeds safe raster limits",
                )
            })?;
            if decoded.width() == 0 || decoded.height() == 0 {
                return Err(err("validation", "Image must not be empty"));
            }
        }
        (None, Some(url)) => {
            let url = url
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 8192)
                .ok_or_else(|| err("validation", "Image URL must be a bounded string"))?;
            let parsed =
                url::Url::parse(url).map_err(|_| err("validation", "Invalid image URL"))?;
            if parsed.scheme() != "https"
                || parsed.host_str().is_none()
                || !parsed.username().is_empty()
                || parsed.password().is_some()
            {
                return Err(err(
                    "validation",
                    "Image URL requires credential-free HTTPS",
                ));
            }
            if let Some(mime) = image.get("mimeType") {
                if !mime.is_null()
                    && mime
                        .as_str()
                        .is_none_or(|s| !matches!(s, "image/png" | "image/jpeg" | "image/webp"))
                {
                    return Err(err("validation", "Unsupported image MIME"));
                }
            }
        }
        _ => {
            return Err(err(
                "validation",
                "Image requires exactly one base64 payload or HTTPS URL",
            ))
        }
    }
    if let Some(v) = image.get("validation") {
        if !v.is_string() {
            return Err(err("validation", "Image validation label must be a string"));
        }
    }
    Ok(())
}

struct JsonBudget {
    remaining: usize,
}
impl std::io::Write for JsonBudget {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.remaining {
            return Err(std::io::Error::other("JSON budget exceeded"));
        }
        self.remaining -= bytes.len();
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
