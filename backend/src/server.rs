//! 服务器状态管理与协作状态维护。
//!
//! 该模块定义了 `ServerState` 结构，用于管理：
//! - 所有已连接客户端的连接信息；
//! - 使用广播通道将绘图命令分发给所有客户端；
//! - 维护绘图操作的历史记录（用于新客户端同步）。

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};
use crate::models::ClientInfo;

/// 服务器全局状态，包含客户端连接、广播通道和绘图历史。
///
/// # Fields
/// - `clients`: 所有已连接客户端的映射表，使用 `Mutex` 保证线程安全。
/// - `broadcast_tx`: 广播通道的发送端，用于将消息分发给所有订阅客户端。
/// - `drawing_history`: 绘图命令历史，新连接的客户端会接收该历史以同步状态。
pub struct ServerState {
    pub clients: Arc<Mutex<HashMap<String, ClientInfo>>>,
    pub broadcast_tx: broadcast::Sender<String>,
    pub drawing_history: Arc<Mutex<Vec<String>>>, // 存储绘图历史命令
}

impl ServerState {
    /// 创建新的服务器状态。
    ///
    /// 初始化一个新的 `ServerState`，包含：
    /// - 空的客户端映射表；
    /// - 容量为 1000 的广播通道；
    /// - 空的绘图历史记录。
    pub fn new() -> Self {
        let (broadcast_tx, _) = broadcast::channel(1000);
        Self {
            clients: Arc::new(Mutex::new(HashMap::new())),
            broadcast_tx,
            drawing_history: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// 添加一个新客户端到连接列表。
    ///
    /// # Arguments
    /// * `client_id` - 客户端的唯一标识符。
    /// * `client_info` - 客户端的连接信息。
    pub async fn add_client(&self, client_id: String, client_info: ClientInfo) {
        let mut clients = self.clients.lock().await;
        clients.insert(client_id, client_info);
    }

    /// 从连接列表移除指定的客户端。
    ///
    /// # Arguments
    /// * `client_id` - 要移除的客户端的唯一标识符。
    pub async fn remove_client(&self, client_id: &str) {
        let mut clients = self.clients.lock().await;
        clients.remove(client_id);
    }

    /// 向所有订阅的客户端广播一条消息。
    ///
    /// # Arguments
    /// * `message` - 要广播的消息字符串。
    ///
    /// # Returns
    /// 返回成功接收消息的客户端数量，或广播错误。
    pub fn broadcast_message(&self, message: String) -> Result<usize, broadcast::error::SendError<String>> {
        self.broadcast_tx.send(message)
    }

    /// 创建一个新的广播接收器以订阅消息。
    ///
    /// # Returns
    /// 返回一个新的广播接收器，调用者可以通过 `recv()` 接收广播消息。
    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.broadcast_tx.subscribe()
    }

    /// 将绘图命令添加到历史记录。
    ///
    /// 历史记录最多保留 1000 条命令，超过时自动删除最早的命令。
    ///
    /// # Arguments
    /// * `command` - 绘图命令的 JSON 字符串表示。
    pub async fn add_to_history(&self, command: String) {
        let mut history = self.drawing_history.lock().await;
        history.push(command);

        // 限制历史记录数量，避免内存无限增长
        const MAX_HISTORY_SIZE: usize = 1000;
        let len = history.len();
        if len > MAX_HISTORY_SIZE {
            history.drain(0..len - MAX_HISTORY_SIZE);
        }
    }

    /// 获取完整的绘图历史记录。
    ///
    /// # Returns
    /// 返回所有历史绘图命令的克隆副本。
    pub async fn get_history(&self) -> Vec<String> {
        let history = self.drawing_history.lock().await;
        history.clone()
    }

    /// 清空绘图历史记录。
    ///
    /// 当服务器收到 `Clear` 命令时调用此方法以清空所有历史记录。
    pub async fn clear_history(&self) {
        let mut history = self.drawing_history.lock().await;
        history.clear();
    }
}