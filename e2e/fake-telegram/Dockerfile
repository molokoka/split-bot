# Copies the app `./gradlew :e2e:fake-telegram:installDist` built on the host; nothing is compiled inside Docker.
FROM eclipse-temurin:17-jre-jammy
WORKDIR /app
COPY e2e/fake-telegram/build/install/fake-telegram ./

EXPOSE 8081
ENTRYPOINT ["./bin/fake-telegram"]
