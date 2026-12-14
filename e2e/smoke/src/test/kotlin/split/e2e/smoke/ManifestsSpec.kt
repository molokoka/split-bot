package split.e2e.smoke

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.collections.shouldNotBeEmpty
import io.kotest.matchers.string.shouldContain
import java.io.File

private val repoRoot = File(System.getProperty("split.e2e.repoRoot") ?: error("split.e2e.repoRoot is not set"))

class ManifestsSpec :
    StringSpec({
        "production manifests carry no sqlite sidecar" {
            val base = File(repoRoot, "k8s/base").listFiles().orEmpty().filter { it.extension == "yaml" }
            base.shouldNotBeEmpty()

            base.filter { it.readText().contains("sqlite", ignoreCase = true) }.shouldBeEmpty()
        }

        "the e2e overlay adds the sqlite sidecar on the bot's data volume" {
            val overlay = File(repoRoot, "k8s/overlays/e2e/kustomization.yaml").readText()

            overlay shouldContain "path: /spec/template/spec/containers/-"
            overlay shouldContain "name: sqlite"
            overlay shouldContain "image: $DB_SIDECAR_IMAGE"
            overlay shouldContain "mountPath: /data"
        }
    })
