FROM dhi.io/rust:1-dev AS rust-build
WORKDIR /app

COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release

FROM dhi.io/rust:1
WORKDIR /app

COPY --from=rust-build /app/target/release/oasis-discord-bot ./oasis-discord-bot

CMD ["./oasis-discord-bot"]
