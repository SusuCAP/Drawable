//! WebSocket 客户端连接处理与绘图命令分发。
//!
//! 该模块实现了客户端连接的核心逻辑：
//! - 建立 WebSocket 连接并为新客户端发送历史绘图数据；
//! - 接收并处理客户端发送的绘图命令（绘线、擦除、清空）；
//! - 验证绘图命令的参数并将有效命令广播给所有客户端；
//! - 使用 `tokio::select!` 并发处理客户端消息和广播消息。

use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpStream;
use tokio_tungstenite::{accept_async, tungstenite::Message};
use futures_util::{SinkExt, StreamExt};
use serde_json;
use uuid::Uuid;

use crate::models::{DrawingCommand, ClientInfo};
use crate::server::ServerState;

/// 处理单个 WebSocket 客户端连接的核心逻辑。
///
/// 该函数执行以下步骤：
/// 1. 将 TCP 流升级为 WebSocket；
/// 2. 为客户端生成唯一 ID 并添加到服务器状态；
/// 3. 发送历史绘图数据给新连接的客户端以进行状态同步；
/// 4. 使用 `tokio::select!` 同时处理：
///    - 客户端发送的消息（绘图命令、关闭信号）；
///    - 来自其他客户端的广播消息；
/// 5. 客户端断开连接时清理资源。
///
/// # Arguments
/// * `stream` - 从客户端连接得到的 TCP 流。
/// * `addr` - 客户端的网络地址。
/// * `state` - 共享的服务器状态（包含客户端列表、广播通道和绘图历史）。
///
/// # Errors
/// 返回一个 `Err` 当 WebSocket 操作或消息处理失败时。
pub async fn handle_client(
    stream: TcpStream,
    addr: SocketAddr,
    state: Arc<ServerState>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ws_stream = accept_async(stream).await?;
    let (mut ws_sender, mut ws_receiver) = ws_stream.split();
    
    let client_id = Uuid::new_v4().to_string();
    let client_info = ClientInfo {
        id: client_id.clone(),
        addr,
        connected_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    };
    
    // 添加客户端到连接列表
    state.add_client(client_id.clone(), client_info.clone()).await;
    
    println!("客户端 {} 已连接，地址: {}，连接时间: {}", 
             client_info.id, client_info.addr, client_info.connected_at);
    
    // 发送历史绘图数据给新连接的客户端
    let history = state.get_history().await;
    for command in history {
        if let Err(e) = ws_sender.send(Message::Text(command)).await {
            println!("发送历史数据失败: {}", e);
            break;
        }
    }
    
    // 创建广播接收器
    let mut broadcast_rx = state.subscribe();
    
    // 使用 select! 宏同时处理接收消息和广播消息
    loop {
        tokio::select! {
            // 处理客户端发送的消息
            msg = ws_receiver.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if let Err(e) = handle_drawing_command(&text, &state, &mut ws_sender).await {
                            println!("处理绘图命令失败: {}", e);
                        }
                    }
                    Some(Ok(Message::Close(_))) => {
                        println!("客户端 {} 断开连接", client_info.id);
                        break;
                    }
                    Some(Err(e)) => {
                        println!("WebSocket 错误: {}", e);
                        break;
                    }
                    None => {
                        println!("WebSocket 连接已关闭");
                        break;
                    }
                    _ => {}
                }
            }
            // 处理广播消息
            broadcast_msg = broadcast_rx.recv() => {
                match broadcast_msg {
                    Ok(message) => {
                        if let Err(e) = ws_sender.send(Message::Text(message)).await {
                            println!("发送广播消息失败: {}", e);
                            break;
                        }
                    }
                    Err(_) => {
                        // 广播通道关闭
                        break;
                    }
                }
            }
        }
    }
    
    // 清理客户端连接
    state.remove_client(&client_info.id).await;
    println!("客户端 {} 已清理", client_info.id);

    Ok(())
}

/// 处理并验证绘图命令，然后将其广播给所有客户端。
///
/// 该函数执行以下步骤：
/// 1. 从 JSON 字符串反序列化绘图命令；
/// 2. 调用 `validate()` 验证命令参数（笔刷大小、橡皮大小等）；
/// 3. 如果是 `Clear` 命令，清空服务器的绘图历史；
/// 4. 其他有效命令添加到绘图历史，然后广播给所有客户端；
/// 5. 如果验证失败，发送错误响应给客户端。
///
/// # Arguments
/// * `text` - 包含绘图命令的 JSON 字符串。
/// * `state` - 共享的服务器状态。
/// * `ws_sender` - WebSocket 发送端，用于向客户端发送错误消息或确认。
///
/// # Errors
/// 返回一个 `Err` 当 WebSocket 发送操作失败时。
async fn handle_drawing_command(
    text: &str,
    state: &Arc<ServerState>,
    ws_sender: &mut futures_util::stream::SplitSink<tokio_tungstenite::WebSocketStream<TcpStream>, Message>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // 解析绘图命令
    match serde_json::from_str::<DrawingCommand>(text) {
        Ok(command) => {
            // 验证命令参数
            match command.validate() {
                Ok(()) => {
                    println!("收到绘图命令: {:?}", command);
                    
                    // 检查是否是Clear命令，如果是则清空历史记录
                    match command {
                        DrawingCommand::Clear { .. } => {
                            state.clear_history().await;
                        }
                        _ => {
                            // 将有效的绘图命令添加到历史记录
                            state.add_to_history(text.to_string()).await;
                        }
                    }
                    
                    // 广播给所有其他客户端
                    if let Err(e) = state.broadcast_message(text.to_string()) {
                        println!("广播消息失败: {}", e);
                    }
                }
                Err(validation_error) => {
                    println!("命令验证失败: {:?}", validation_error);
                    
                    // 发送错误消息给客户端
                    let error_response = serde_json::json!({
                        "type": "error",
                        "message": validation_error.message,
                        "field": validation_error.field,
                        "value": validation_error.value
                    });
                    
                    if let Err(e) = ws_sender.send(Message::Text(error_response.to_string())).await {
                        println!("发送错误消息失败: {}", e);
                    }
                }
            }
        }
        Err(e) => {
            println!("解析绘图命令失败: {}, 原始消息: {}", e, text);
        }
    }
    
    Ok(())
}