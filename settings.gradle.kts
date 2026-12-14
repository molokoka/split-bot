rootProject.name = "split"

include("core")
include("storage")
include("telegram")

// The bot's image build leaves e2e/ out of its context (Dockerfile.dockerignore), so include only what is there.
listOf("e2e:fake-telegram", "e2e:smoke")
    .filter { file(it.replace(':', '/')).isDirectory }
    .forEach { include(it) }

// The smoke suite deploys to a kind cluster, so it runs only when asked for by its full path.
val smokeTask = ":e2e:smoke:test"
val smokeRequested = gradle.startParameter.taskNames.any { it == smokeTask || it == smokeTask.removePrefix(":") }
if (file("e2e/smoke").isDirectory && !smokeRequested) {
    gradle.startParameter.setExcludedTaskNames(gradle.startParameter.excludedTaskNames + smokeTask)
    val couldSelectSmoke = gradle.startParameter.taskNames.any { it.substringAfterLast(':') in setOf("test", "check", "build") }
    if (couldSelectSmoke) println("Skipping $smokeTask (the kind cluster suite); run it by that full path.")
}
