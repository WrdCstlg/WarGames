use cloud_gateway::{build_gateway_router, GatewayAppState};
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let state = GatewayAppState::default();
    let app = build_gateway_router(state);
    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind cloud-gateway listener");
    axum::serve(listener, app)
        .await
        .expect("run cloud-gateway server");
}
