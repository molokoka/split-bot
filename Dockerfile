# Copies the app `./gradlew :telegram:installDist` built on the host; nothing is compiled inside Docker.
FROM eclipse-temurin:17-jre-jammy
WORKDIR /app
COPY telegram/build/install/telegram ./

ENTRYPOINT ["./bin/telegram"]
