rootProject.name = "split"

include("core")
include("storage")
include("telegram")

include("e2e:fake-telegram")
include("e2e:smoke")

// The smoke suite deploys to a kind cluster, so it runs only when asked for by its full path.
val smokeTask = ":e2e:smoke:test"
val smokeRequested = gradle.startParameter.taskNames.any { it == smokeTask || it == smokeTask.removePrefix(":") }
if (!smokeRequested) {
    gradle.startParameter.setExcludedTaskNames(gradle.startParameter.excludedTaskNames + smokeTask)
    val couldSelectSmoke = gradle.startParameter.taskNames.any { it.substringAfterLast(':') in setOf("test", "check", "build") }
    if (couldSelectSmoke) println("Skipping $smokeTask (the kind cluster suite); run it by that full path.")
}
