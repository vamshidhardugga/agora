FROM rust:1.100.1-trixie AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --locked

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=builder /app/target/release/agora /usr/local/bin/agora
ENTRYPOINT ["/usr/local/bin/agora"]
