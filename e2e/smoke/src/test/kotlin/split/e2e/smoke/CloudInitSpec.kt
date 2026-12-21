package split.e2e.smoke

import io.kotest.assertions.withClue
import io.kotest.core.spec.style.StringSpec
import io.kotest.engine.spec.tempdir
import io.kotest.matchers.collections.shouldContain
import io.kotest.matchers.collections.shouldContainAll
import io.kotest.matchers.shouldBe
import io.kotest.matchers.string.shouldContain
import io.kotest.matchers.string.shouldNotContain
import org.snakeyaml.engine.v2.api.Load
import org.snakeyaml.engine.v2.api.LoadSettings
import java.io.File

private val repoRoot = File(System.getProperty("split.e2e.repoRoot") ?: error("split.e2e.repoRoot is not set"))
private const val VOLUME_SCRIPT = "/usr/local/sbin/split-data-volume"
private const val VOLUME = "/dev/sdb"

@Suppress("UNCHECKED_CAST")
private fun cloudInit(): Map<String, Any?> {
    val text = File(repoRoot, "deploy/cloud-init.yaml").readText()
    text.lines().first() shouldBe "#cloud-config"
    return Load(LoadSettings.builder().build()).loadFromString(text) as Map<String, Any?>
}

@Suppress("UNCHECKED_CAST")
private fun Map<String, Any?>.list(key: String): List<Any?> = this[key] as List<Any?>? ?: emptyList()

@Suppress("UNCHECKED_CAST")
private fun Map<String, Any?>.writtenFile(path: String): String =
    list("write_files")
        .map { it as Map<String, Any?> }
        .single { it["path"] == path }["content"] as String

private fun Map<String, Any?>.runcmd(): List<String> =
    list("runcmd").map { command -> if (command is List<*>) command.joinToString(" ") else command.toString() }

private data class Volume(
    val type: String = "",
    val label: String = "",
    val partitionTable: String = "",
    val probeExit: Int? = null,
    val zeroed: Boolean = true,
)

private class VolumeBoot(
    private val dir: File,
    attached: Volume?,
    rootParent: String = "sda",
) {
    val mount = File(dir, "mnt/split-data")
    val dataFolder = File(mount, "bot")
    val fstab = File(dir, "fstab").apply { writeText("LABEL=cloudimg-rootfs / ext4 defaults 0 1\n") }
    private val calls = File(dir, "calls")
    private val mounted = File(dir, "mounted")
    private val stubs = File(dir, "stubs").apply { mkdirs() }

    init {
        val disks = if (attached == null) "/dev/sda disk" else "/dev/sda disk\n$VOLUME disk"
        stub("findmnt", """[ "$*" = "-no SOURCE /" ] && echo /dev/sda1""")
        stub(
            "lsblk",
            """
            case "$*" in
              "-no PKNAME /dev/sda1") echo "$rootParent" ;;
              "-dnpo NAME,TYPE") printf '%s\n' "$disks" ;;
              *) exit 1 ;;
            esac
            """,
        )
        stub(
            "blkid",
            """
            [ "${'$'}{*: -1}" = "$VOLUME" ] || exit 2
            ${attached?.probeExit?.let { "exit $it" }.orEmpty()}
            case "$*" in
              "-p $VOLUME") value="${attached?.run { type + label + partitionTable }.orEmpty()}" ;;
              *" TYPE "*) value="${attached?.type.orEmpty()}" ;;
              *" LABEL "*) value="${attached?.label.orEmpty()}" ;;
              *" PTTYPE "*) value="${attached?.partitionTable.orEmpty()}" ;;
            esac
            [ -n "${'$'}value" ] || exit 2
            echo "${'$'}value"
            """,
        )
        stub("cmp", if (attached?.zeroed == false) "exit 1" else "exit 0")
        stub("mkfs.ext4", "")
        stub("mount", "touch '$mounted'")
        stub("mountpoint", "[ -e '$mounted' ]")
    }

    private fun stub(
        name: String,
        body: String,
    ) {
        File(stubs, name).apply {
            writeText("#!/bin/bash\necho \"$name $*\" >> '$calls'\n${body.trimIndent()}\n")
            setExecutable(true)
        }
    }

    fun boot(): CommandResult {
        val script = File(dir, "split-data-volume").apply { writeText(cloudInit().writtenFile(VOLUME_SCRIPT)) }
        val command =
            listOf(
                "env",
                "PATH=${stubs.path}:/usr/bin:/bin",
                "SPLIT_DATA_MOUNT=${mount.path}",
                "SPLIT_FSTAB=${fstab.path}",
                "bash",
                script.path,
            )
        return ProcessCommandRunner().run(command)
    }

    fun calls(): List<String> = if (calls.exists()) calls.readLines() else emptyList()
}

class CloudInitSpec :
    StringSpec({
        "cloud-init allows key-only SSH" {
            val config = cloudInit()

            config["ssh_pwauth"] shouldBe false
            val sshd = config.writtenFile("/etc/ssh/sshd_config.d/10-split.conf").lines()
            sshd shouldContain "PasswordAuthentication no"
            sshd shouldContain "KbdInteractiveAuthentication no"
            sshd shouldContain "PermitRootLogin prohibit-password"
            config.runcmd() shouldContain "systemctl restart ssh"
        }

        "cloud-init formats only a blank volume" {
            withClue("a blank volume is formatted, mounted and given the data folder") {
                val vps = VolumeBoot(tempdir(), Volume())
                vps.boot().exitCode shouldBe 0
                vps.calls() shouldContain "mkfs.ext4 -L split-data $VOLUME"
                vps.calls() shouldContain "mount ${vps.mount.path}"
                vps.dataFolder.isDirectory shouldBe true
            }
            withClue("a split-data volume is mounted, never formatted") {
                val vps = VolumeBoot(tempdir(), Volume(type = "ext4", label = "split-data"))
                vps.boot().exitCode shouldBe 0
                vps.calls().filter { it.startsWith("mkfs") } shouldBe emptyList()
                vps.calls() shouldContain "mount ${vps.mount.path}"
                vps.dataFolder.isDirectory shouldBe true
            }
            listOf(
                Volume(type = "xfs", label = "split-data"),
                Volume(type = "ext4", label = "other"),
                Volume(partitionTable = "gpt"),
            ).forEach { volume ->
                withClue("$volume is neither formatted nor mounted") {
                    val vps = VolumeBoot(tempdir(), volume)
                    val result = vps.boot()
                    result.exitCode shouldBe 0
                    vps.calls().filter { it.startsWith("mkfs") || it.startsWith("mount ") } shouldBe emptyList()
                    result.stdout shouldContain VOLUME
                    vps.dataFolder.exists() shouldBe false
                }
            }
            listOf(8, 4).forEach { exit ->
                withClue("a volume blkid cannot read (exit $exit) is neither formatted nor mounted") {
                    val vps = VolumeBoot(tempdir(), Volume(probeExit = exit))
                    val result = vps.boot()
                    result.exitCode shouldBe 0
                    vps.calls().filter { it.startsWith("mkfs") || it.startsWith("mount ") } shouldBe emptyList()
                    result.stdout shouldContain VOLUME
                    vps.dataFolder.exists() shouldBe false
                }
            }
            withClue("a volume blkid calls blank but with data in its first MiB is neither formatted nor mounted") {
                val vps = VolumeBoot(tempdir(), Volume(zeroed = false))
                val result = vps.boot()
                result.exitCode shouldBe 0
                vps.calls().filter { it.startsWith("mkfs") || it.startsWith("mount ") } shouldBe emptyList()
                result.stdout shouldContain VOLUME
                vps.dataFolder.exists() shouldBe false
            }
            withClue("a root disk lsblk cannot name stops before any disk is picked") {
                val vps = VolumeBoot(tempdir(), Volume(), rootParent = "")
                val result = vps.boot()
                result.exitCode shouldBe 0
                val touched = vps.calls().filter { call -> listOf("blkid", "mkfs", "mount ").any(call::startsWith) }
                touched shouldBe emptyList()
                result.stdout shouldContain "root disk"
                vps.dataFolder.exists() shouldBe false
            }
            withClue("without a volume the boot goes on and no data folder appears") {
                val vps = VolumeBoot(tempdir(), attached = null)
                val result = vps.boot()
                result.exitCode shouldBe 0
                vps.calls().filter { it.startsWith("mkfs") || it.startsWith("mount ") } shouldBe emptyList()
                vps.dataFolder.exists() shouldBe false
                result.stdout shouldContain "no data volume"
            }
        }

        "cloud-init mounts the volume by label with nofail, before Docker starts" {
            val vps = VolumeBoot(tempdir(), attached = null)

            vps.boot()
            vps.boot()

            val entries = vps.fstab.readLines().filter { it.startsWith("LABEL=split-data ") }
            val options = "defaults,nofail,x-systemd.before=docker.service"
            entries shouldBe listOf("LABEL=split-data ${vps.mount.path} ext4 $options 0 2")
            cloudInit().runcmd() shouldContain VOLUME_SCRIPT
        }

        "cloud-init installs Docker enabled at boot" {
            val config = cloudInit()

            config.list("packages") shouldContainAll listOf("docker-ce", "docker-compose-plugin")
            config.runcmd() shouldContain "systemctl enable --now docker"
        }

        "cloud-init turns on unattended upgrades without reboot" {
            val config = cloudInit()

            config.list("packages") shouldContain "unattended-upgrades"
            config.writtenFile("/etc/apt/apt.conf.d/20auto-upgrades").lines() shouldContainAll
                listOf("APT::Periodic::Update-Package-Lists \"1\";", "APT::Periodic::Unattended-Upgrade \"1\";")
            val upgrades = config.writtenFile("/etc/apt/apt.conf.d/52split-unattended-upgrades")
            upgrades shouldContain "Unattended-Upgrade::Automatic-Reboot \"false\";"
            upgrades shouldNotContain "\"true\""
        }
    })
