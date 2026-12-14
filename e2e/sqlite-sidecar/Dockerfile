# The smoke suite's window into the bot's database: the e2e overlay runs it next to the bot, on the same /data volume.
FROM alpine:3.20
RUN apk add --no-cache sqlite
# As PID 1, a bare sleep ignores SIGTERM, which stalls every pod stop for the full 30 s grace period.
ENTRYPOINT ["sh", "-c", "trap 'exit 0' TERM; sleep infinity & wait"]
