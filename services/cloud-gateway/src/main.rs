use cloud_gateway::{
    build_gateway_router, execute_local_healthcheck, resolve_gateway_bind_addr, GatewayAppState,
};

#[tokio::main]
async fn main() {
    let bind_env = std::env::var("POLEMOS_GATEWAY_BIND").ok();
    let addr = resolve_gateway_bind_addr(bind_env.as_deref())
        .expect("valid POLEMOS_GATEWAY_BIND socket address");

    if std::env::args().any(|arg| arg == "--healthcheck") {
        if let Err(err) = execute_local_healthcheck(addr.port()) {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return;
    }

    let theater_env = std::env::var("POLEMOS_DEFAULT_THEATER")
        .ok()
        .unwrap_or_else(|| "suwalki_baltic".to_string());
    let state = GatewayAppState::from_theater_or_default(Some(&theater_env));
    let app = build_gateway_router(state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind cloud-gateway listener");
    axum::serve(listener, app)
        .await
        .expect("run cloud-gateway server");
}
