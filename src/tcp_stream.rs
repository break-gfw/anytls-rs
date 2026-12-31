#[allow(dead_code)]
pub(crate) async fn tokio_create(addr: std::net::SocketAddr) -> std::io::Result<tokio::net::TcpStream> {
    #[cfg(target_os = "android")]
    {
        let socket = if addr.is_ipv4() {
            tokio::net::TcpSocket::new_v4()?
        } else {
            tokio::net::TcpSocket::new_v6()?
        };

        use std::os::fd::AsRawFd;
        #[cfg(all(target_os = "android", feature = "ffi"))]
        crate::android::protect_socket(socket.as_raw_fd()).map_err(std::io::Error::other)?;
        socket.connect(addr).await
    }

    #[cfg(not(target_os = "android"))]
    tokio::net::TcpStream::connect(addr).await
}

pub(crate) async fn tokio_create_many(addresses: &[std::net::SocketAddr]) -> std::io::Result<tokio::net::TcpStream> {
    #[cfg(target_os = "android")]
    {
        let mut last_error = None;
        for addr in addresses {
            match tokio_create(*addr).await {
                Ok(stream) => return Ok(stream),
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or_else(|| std::io::Error::other("no resolved server addresses")))
    }

    #[cfg(not(target_os = "android"))]
    tokio::net::TcpStream::connect(addresses).await
}
