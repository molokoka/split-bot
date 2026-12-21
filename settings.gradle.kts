rootProject.name = "split"

include("e2e:fake-telegram")
include("e2e:smoke")

// The smoke suite needs Docker, so it runs only when asked for by its full path.
val smokeSuite = ":e2e:smoke:test"
val requested = gradle.startParameter.taskNames
if (requested.none { it == smokeSuite || it == smokeSuite.removePrefix(":") }) {
    gradle.startParameter.setExcludedTaskNames(gradle.startParameter.excludedTaskNames + smokeSuite)
    if (requested.any { it.substringAfterLast(':') in setOf("test", "check", "build") }) {
        println("Skipping $smokeSuite (the Compose smoke suite); run it by that full path.")
    }
}
