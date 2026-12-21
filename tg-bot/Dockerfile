FROM dhi.io/rust:1-dev AS rust-build
WORKDIR /app

COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs && cargo build --release && rm -rf src
COPY src ./src
RUN touch src/main.rs && cargo build --release

FROM dhi.io/rust:1
WORKDIR /app

COPY --from=rust-build /app/target/release/oasis-telegram-bot ./oasis-telegram-bot

CMD ["./oasis-telegram-bot"]
