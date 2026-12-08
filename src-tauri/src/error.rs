use std::fmt::Display;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Message(String),
}

impl AppError {
    pub fn message(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }
}

impl From<sqlx::Error> for AppError {
    fn from(value: sqlx::Error) -> Self {
        Self::Message(format!("数据库错误: {value}"))
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        Self::Message(format!("文件错误: {value}"))
    }
}

impl From<zip::result::ZipError> for AppError {
    fn from(value: zip::result::ZipError) -> Self {
        Self::Message(format!("压缩文件错误: {value}"))
    }
}

pub fn redact(text: impl Display, secret: &str) -> String {
    let rendered = text.to_string();
    if secret.is_empty() {
        rendered
    } else {
        rendered.replace(secret, "******")
    }
}
