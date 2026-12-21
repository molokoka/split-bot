plugins {
    kotlin("jvm") version "2.4.0"
    kotlin("plugin.serialization") version "2.4.0"
    id("org.jlleitschuh.gradle.ktlint") version "14.2.0"
    id("io.gitlab.arturbosch.detekt") version "1.23.8"
}

repositories {
    mavenCentral()
}

val kotestVersion = "5.9.1"
val ktorVersion = "3.5.2"

// src/smoke holds the smoke suite, which `test` runs against Docker Compose; src/test holds the unit tests.
val smokeSourceSet =
    sourceSets.create("smoke") {
        compileClasspath += sourceSets.main.get().output
        runtimeClasspath += sourceSets.main.get().output
    }

configurations[smokeSourceSet.implementationConfigurationName].extendsFrom(configurations.implementation.get())

dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0")
    implementation("io.ktor:ktor-client-core:$ktorVersion")
    implementation("io.ktor:ktor-client-cio:$ktorVersion")
    implementation("io.kotest:kotest-framework-api:$kotestVersion")

    testImplementation("io.kotest:kotest-runner-junit5:$kotestVersion")
    testImplementation("io.kotest:kotest-assertions-core:$kotestVersion")
    testImplementation("io.kotest:kotest-property:$kotestVersion")
    testImplementation("io.ktor:ktor-client-mock:$ktorVersion")
    testImplementation("org.snakeyaml:snakeyaml-engine:2.7")

    "smokeImplementation"("io.kotest:kotest-runner-junit5:$kotestVersion")
    "smokeImplementation"("io.kotest:kotest-assertions-core:$kotestVersion")
}

tasks.test {
    description = "Runs the smoke suite against the bot under Docker Compose."
    testClassesDirs = smokeSourceSet.output.classesDirs
    classpath = smokeSourceSet.runtimeClasspath
    useJUnitPlatform()
    outputs.upToDateWhen { false }
    testLogging {
        events("passed", "failed", "skipped")
        showStandardStreams = true
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
    systemProperty("split.e2e.repoRoot", rootDir.absolutePath)
    // The fake's image only copies its installed app, so it must be built first; the bot's image compiles itself.
    dependsOn(":e2e:fake-telegram:installDist")
}

val unitTest =
    tasks.register<Test>("unitTest") {
        description = "Runs the smoke module's unit tests, without Docker."
        group = "verification"
        testClassesDirs =
            sourceSets.test
                .get()
                .output.classesDirs
        classpath = sourceSets.test.get().runtimeClasspath
        useJUnitPlatform()
        systemProperty("split.e2e.repoRoot", rootDir.absolutePath)
        // DeployComposeSpec and CloudInitSpec read these files, so a change to them must rerun the tests.
        inputs.dir(rootProject.file("deploy")).withPropertyName("deployFiles")
        inputs.file(rootProject.file(".gitignore")).withPropertyName("gitignore")
        // The smoke suite only runs under Docker, so compile it here or a broken spec waits for the next run.
        dependsOn(tasks.named("ktlintCheck"), tasks.named("detekt"), tasks.named(smokeSourceSet.classesTaskName))
    }

tasks.check {
    dependsOn(unitTest)
}

kotlin {
    jvmToolchain(17)
}

detekt {
    config.setFrom("$rootDir/config/detekt/detekt.yml")
    buildUponDefaultConfig = true
    source.setFrom("src/main/kotlin", "src/test/kotlin", "src/smoke/kotlin")
}
