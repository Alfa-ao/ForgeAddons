use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Ошибка файловой системы: {0}")]
    Io(#[from] std::io::Error),
    #[error("Ошибка разбора JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Путь игры не задан")]
    GamePathMissing,
    #[error("Папка аддонов не найдена: {0}")]
    AddonsMissing(String),
    #[error("Некорректный путь: {0}")]
    BadPath(String),
    #[error("Не найдено: {0}")]
    NotFound(String),
    #[error("Лимит GitHub исчерпан, повтор через {0} с")]
    RateLimited(u64),
    #[error("Требуется авторизация GitHub")]
    Unauthorized,
    #[error("Сеть: {0}")]
    Network(String),
    #[error("GitHub: {0}")]
    Github(String),
    #[error("Хранилище учётных данных: {0}")]
    Credential(String),
    #[error("Клиент игры запущен, требуется закрыть AOgame.exe")]
    GameRunning,
    #[error("Файл forge.json не найден: {0}")]
    ForgeMissing(String),
    #[error("Файл XDB не найден: {0}")]
    XdbMissing(String),
    #[error("Аддон не найден: {0}")]
    AddonMissing(String),
    #[error("Отменено")]
    Cancelled,
    #[error("{0}")]
    Message(String)
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;