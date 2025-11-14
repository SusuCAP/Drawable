//! 后端可执行程序入口与启动逻辑。
//!
//! 该模块负责：
//! - 从命令行读取要监听的 IP 与端口（带默认值）；
//! - 绑定 TCP 监听器并接受 WebSocket 连接；
//! - 为每个连接派生一个任务，交由 `handlers::handle_client` 处理。

use std::sync::Arc;
use std::io::{self, Write};
use std::net::{IpAddr, SocketAddr};
use tokio::net::TcpListener;

mod models;
mod server;
mod handlers;

use server::ServerState;
use handlers::handle_client;

/// 从标准输入获取要监听的 IP 地址。
///
/// - 默认值为 `127.0.0.1`（当输入为空时返回默认值）。
/// - 循环读取直到解析出合法的 `IpAddr`。
///
/// # Errors
/// 返回一个 `Err` 当标准输入/输出操作失败或字符串解析失败时。
fn get_ip_input() -> Result<IpAddr, Box<dyn std::error::Error>> {
    loop {
        print!("请输入要监听的IP地址 (默认: 127.0.0.1): ");
        io::stdout().flush()?;
        
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim();
        
        if input.is_empty() {
            return Ok("127.0.0.1".parse()?);
        }
        
        match input.parse::<IpAddr>() {
            Ok(ip) => return Ok(ip),
            Err(_) => println!("无效的IP地址格式，请重新输入！"),
        }
    }
}

/// 从标准输入获取要监听的端口号。
///
/// - 默认端口为 `8080`（当输入为空时返回默认值）。
/// - 验证端口不为 `0`，并且在 `u16` 范围内。
///
/// # Errors
/// 返回一个 `Err` 当标准输入/输出操作失败或解析端口失败时。
fn get_port_input() -> Result<u16, Box<dyn std::error::Error>> {
    loop {
        print!("请输入要监听的端口号 (默认: 8080): ");
        io::stdout().flush()?;
        
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let input = input.trim();
        
        if input.is_empty() {
            return Ok(8080);
        }
        
        match input.parse::<u16>() {
            Ok(port) => {
                if port == 0 {
                    println!("端口号不能为0，请重新输入！");
                    continue;
                }
                return Ok(port);
            }
            Err(_) => println!("无效的端口号格式，请输入1-65535之间的数字！"),
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== 协作绘图服务器 ===");
    
    // 获取用户输入的IP和端口
    let ip = get_ip_input()?;
    let port = get_port_input()?;
    
    let addr = SocketAddr::new(ip, port);
    let listener = TcpListener::bind(&addr).await?;
    
    println!("协作绘图服务器启动成功！");
    println!("监听地址: {}", addr);
    println!("按 Ctrl+C 停止服务器");
    println!("等待客户端连接...\n");
    
    let state = Arc::new(ServerState::new());
    
    while let Ok((stream, client_addr)) = listener.accept().await {
        let state_clone = Arc::clone(&state);
        tokio::spawn(async move {
            if let Err(e) = handle_client(stream, client_addr, state_clone).await {
                println!("处理客户端连接时出错: {}", e);
            }
        });
    }
    
    Ok(())
}
