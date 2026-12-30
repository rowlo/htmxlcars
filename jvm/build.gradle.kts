import java.security.MessageDigest

plugins {
    `java-library`
    `maven-publish`
}

group = "de.rowlo"
// A release takes its version from the git tag, see .github/workflows/build.yml.
version = providers.gradleProperty("releaseVersion").getOrElse("0.1.0-SNAPSHOT")

// ---------------------------------------------------------------- the JAR
//
//   jte/lcars/**                    the templates, as source: jte compiles them together with the templates of the app
//   META-INF/resources/lcars/**     stylesheet, font, scripts, which Spring Boot and every servlet container serve at /lcars/
//
// It holds no class and has no dependency. The two below are for the IDE: without them it knows neither listOf nor Content in
// a template. The source folder is for the IDE, too: it holds no Java, but makes the templates part of this project.

dependencies {
    compileOnly(libs.jte.runtime)
    compileOnly(libs.kotlin.stdlib)
}

val sources: File = file("../components")

sourceSets.main { java.srcDir(File(sources, "jte")) }

val stylesheets: File = File(sources, "css")

// lcars.css with its imports inlined: one request instead of eleven.
val stylesheet: String = File(stylesheets, "lcars.css").readText()
    .replace(Regex("""@import "(.+?)";""")) { File(stylesheets, it.groupValues[1]).readText().trimEnd() }

// Entries of a reproducible JAR all carry the same timestamp, so a browser that revalidates by date would keep an old
// stylesheet forever. The document layout therefore links it with this hash.
val stylesheetHash: String = MessageDigest.getInstance("SHA-256").digest(stylesheet.toByteArray())
    .take(6).joinToString("") { "%02x".format(it) }

val bundleStylesheet = tasks.register<WriteText>("bundleStylesheet") {
    description = "Inlines the imports of lcars.css into one file."
    text = stylesheet
    file = layout.buildDirectory.file("stylesheet/lcars.css")
}

tasks.processResources {
    val hash = stylesheetHash
    inputs.property("stylesheetHash", hash)
    from(File(sources, "jte")) {
        into("jte")
        exclude(".jteroot") // marks the folder for the jte plugin of IntelliJ
        filter { line -> line.replace("@stylesheetHash@", hash) }
    }
    into("META-INF/resources/lcars") { from(bundleStylesheet, File(sources, "font")) }
    into("META-INF/resources/lcars/js") { from(File(sources, "js")) }
    into("META-INF") { from("../LICENSE", "../NOTICE.md") }
}

publishing {
    // The credentials are the Gradle properties githubUsername and githubPassword.
    repositories.maven("https://maven.pkg.github.com/rowlo/htmxlcars") {
        name = "github"
        credentials(PasswordCredentials::class)
    }
    publications.create<MavenPublication>("maven") {
        from(components["java"])
        pom.licenses {
            license {
                name = "MPL-2.0"
                url = "https://www.mozilla.org/MPL/2.0/"
            }
        }
    }
}

// ---------------------------------------------------------------- the gallery
//
// Every component on real pages. It takes the templates out of the finished JAR, the way an app does, so it proves the
// JAR and not the source folder. `check` renders it: a template that does not compile or render fails the build.

val gallery: SourceSet = sourceSets.create("gallery") {
    java.srcDir("../gallery/jte") // for the IDE, as above
}

dependencies {
    "galleryImplementation"(libs.jte.kotlin)
    "galleryCompileOnly"(libs.kotlin.stdlib) // for the IDE, too: jte-kotlin has it at run time only
    "galleryRuntimeOnly"(files(tasks.jar))
}

val galleryTemplates = tasks.register<Sync>("galleryTemplates") {
    description = "Unpacks the templates of the JAR next to those of the gallery."
    from(tasks.jar.map { zipTree(it.archiveFile) }) {
        include("jte/**")
        eachFile { path = path.removePrefix("jte/") }
        includeEmptyDirs = false
    }
    // lcars is a link to components/jte/lcars: the kte plugin of IntelliJ looks for templates below one .jteroot only.
    from("../gallery/jte") { exclude(".jteroot", "lcars") }
    into(layout.buildDirectory.dir("gallery-templates"))
}

val renderGallery = tasks.register<JavaExec>("renderGallery") {
    group = LifecycleBasePlugin.VERIFICATION_GROUP
    description = "Compiles every template and renders the gallery to build/gallery as a static site."
    classpath = gallery.runtimeClasspath
    mainClass = "gallery.Gallery"
    val output = layout.buildDirectory.dir("gallery")
    inputs.files(galleryTemplates).withPathSensitivity(PathSensitivity.RELATIVE)
    outputs.dir(output)
    outputs.cacheIf { true }
    args("render", galleryTemplates.get().destinationDir, output.get().asFile)
}

tasks.register<JavaExec>("serveGallery") {
    group = "application"
    description = "Serves the gallery with live htmx round trips at http://localhost:8080 (-Pport=<port>)."
    classpath = gallery.runtimeClasspath
    mainClass = "gallery.Gallery"
    dependsOn(galleryTemplates)
    args("serve", galleryTemplates.get().destinationDir, providers.gradleProperty("port").getOrElse("8080"))
}

tasks.named<ProcessResources>(gallery.processResourcesTaskName) {
    into("META-INF/resources") { from("../gallery/static") }
}

tasks.check {
    dependsOn(renderGallery)
}

// Templates and gallery run on every Java from 17 on, the minimum of jte.
tasks.withType<JavaCompile>().configureEach {
    options.release = 17
}

@CacheableTask
abstract class WriteText : DefaultTask() {
    @get:Input
    abstract val text: Property<String>

    @get:OutputFile
    abstract val file: RegularFileProperty

    @TaskAction
    fun write() = file.get().asFile.writeText(text.get())
}
