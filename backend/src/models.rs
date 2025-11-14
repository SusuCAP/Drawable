//! 数据模型和序列化支持。
//!
//! 该模块定义了：
//! - `DrawingCommand` 枚举：表示三种绘图操作（绘线、擦除、清空）；
//! - `ClientInfo` 结构：存储客户端连接信息；
//! - `ValidationError` 结构：表示命令验证失败的错误信息；
//! - 自定义反序列化函数以支持字符串到数值的转换。

use serde::{Deserialize, Serialize, Deserializer};
use std::net::SocketAddr;

/// 自定义反序列化函数，支持从字符串或数字解析 `f64` 值。
///
/// 该函数允许接收的 JSON 数据既可以是数字形式也可以是字符串形式，
/// 例如 `"brush_size": 5` 或 `"brush_size": "5"` 都能被正确解析。
///
/// # Arguments
/// * `deserializer` - serde 反序列化器。
///
/// # Returns
/// 成功返回解析后的 `f64` 值，失败返回反序列化错误。
pub fn deserialize_f64_from_string<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de::{self, Visitor};
    use std::fmt;

    struct F64Visitor;

    impl<'de> Visitor<'de> for F64Visitor {
        type Value = f64;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("a number or a string representing a number")
        }

        fn visit_f64<E>(self, value: f64) -> Result<f64, E>
        where
            E: de::Error,
        {
            Ok(value)
        }

        fn visit_i64<E>(self, value: i64) -> Result<f64, E>
        where
            E: de::Error,
        {
            Ok(value as f64)
        }

        fn visit_u64<E>(self, value: u64) -> Result<f64, E>
        where
            E: de::Error,
        {
            Ok(value as f64)
        }

        fn visit_str<E>(self, value: &str) -> Result<f64, E>
        where
            E: de::Error,
        {
            value.parse::<f64>().map_err(de::Error::custom)
        }
    }

    deserializer.deserialize_any(F64Visitor)
}

/// 绘图命令的枚举表示，使用 serde 的 tag 进行 JSON 序列化。
///
/// 支持三种命令类型：
/// - `Line`：绘制直线，包括起点、终点、颜色和笔刷大小；
/// - `Erase`：擦除指定圆形区域的内容；
/// - `Clear`：清空整个画布并清除历史记录。
///
/// # Example
/// ```json
/// {"type":"line","id":"uuid","start_x":10,"start_y":20,"end_x":30,"end_y":40,"color":"#000000","brush_size":5,"timestamp":1234567890}
/// {"type":"erase","id":"uuid","x":100,"y":100,"size":10,"timestamp":1234567890}
/// {"type":"clear","id":"uuid","timestamp":1234567890}
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DrawingCommand {
    #[serde(rename = "line")]
    Line {
        id: String,
        start_x: f64,
        start_y: f64,
        end_x: f64,
        end_y: f64,
        color: String,
        #[serde(deserialize_with = "deserialize_f64_from_string")]
        brush_size: f64,
        timestamp: u64,
    },
    #[serde(rename = "erase")]
    Erase {
        id: String,
        x: f64,
        y: f64,
        #[serde(deserialize_with = "deserialize_f64_from_string")]
        size: f64,
        timestamp: u64,
    },
    #[serde(rename = "clear")]
    Clear {
        id: String,
        timestamp: u64,
    },
}

/// 命令验证失败时返回的错误信息。
///
/// # Fields
/// - `message`：人类可读的错误描述。
/// - `field`：验证失败的字段名称。
/// - `value`：导致验证失败的字段值。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationError {
    pub message: String,
    pub field: String,
    pub value: f64,
}

/// 客户端连接信息，用于跟踪已连接的客户端。
///
/// # Fields
/// - `id`：客户端的唯一标识符（UUID）。
/// - `addr`：客户端的网络地址和端口。
/// - `connected_at`：客户端连接时的 Unix 时间戳。
#[derive(Debug, Clone)]
pub struct ClientInfo {
    pub id: String,
    pub addr: SocketAddr,
    pub connected_at: u64,
}

impl DrawingCommand {
    /// 验证绘图命令的参数是否满足约束条件。
    ///
    /// 验证规则：
    /// - `Line` 命令：笔刷大小必须在 1.0 到 20.0 之间；
    /// - `Erase` 命令：橡皮大小必须在 5.0 到 50.0 之间；
    /// - `Clear` 命令：无需验证。
    ///
    /// # Returns
    /// 成功返回 `Ok(())`，验证失败返回包含错误信息的 `Err(ValidationError)`。
    pub fn validate(&self) -> Result<(), ValidationError> {
        match self {
            DrawingCommand::Line { brush_size, .. } => {
                if *brush_size < 1.0 || *brush_size > 20.0 {
                    return Err(ValidationError {
                        message: "画笔大小必须在1-20之间".to_string(),
                        field: "brush_size".to_string(),
                        value: *brush_size,
                    });
                }
            }
            DrawingCommand::Erase { size, .. } => {
                if *size < 5.0 || *size > 50.0 {
                    return Err(ValidationError {
                        message: "橡皮大小必须在5-50之间".to_string(),
                        field: "size".to_string(),
                        value: *size,
                    });
                }
            }
            DrawingCommand::Clear { .. } => {
                // Clear命令不需要验证大小
            }
        }
        Ok(())
    }
}