// Root project — no build logic of its own beyond this; see core/build.gradle.kts.

// :e2e:smoke:test is the cluster suite and is left out of a plain `test`; its unit tests are not.
// A Test task, not a plain one, so `test --tests ...` keeps working across projects.
tasks.register<Test>("test") {
    testClassesDirs = files()
    classpath = files()
    filter.isFailOnNoMatchingTests = false
    binaryResultsDirectory.set(layout.buildDirectory.dir("test-results/test/binary"))
    reports.html.outputLocation.set(layout.buildDirectory.dir("reports/tests/test"))
    reports.junitXml.outputLocation.set(layout.buildDirectory.dir("test-results/test"))
    findProject(":e2e:smoke")?.let { dependsOn("${it.path}:unitTest") }
}
