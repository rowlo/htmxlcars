package gallery;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import gg.jte.ContentType;
import gg.jte.TemplateEngine;
import gg.jte.output.StringOutput;
import gg.jte.resolve.DirectoryCodeResolver;
import gg.jte.runtime.Constants;

import java.io.File;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.Executors;
import java.util.stream.Stream;

/**
 * Renders the gallery to static files, or serves it with live htmx round trips.
 *
 * <pre>
 *   Gallery render &lt;templates&gt; &lt;output folder&gt;
 *   Gallery serve  &lt;templates&gt; &lt;port&gt;
 * </pre>
 *
 * A page is a template in gallery/pages, an endpoint a template in gallery/api. Both take one parameter, the request
 * parameters, so a new page or endpoint needs no line of Java.
 */
public final class Gallery {
    private static final String ASSETS = "META-INF/resources";
    private static final String CLIENT_COOKIE = "htmxlcars-gallery";
    private static final Map<String, String> CONTENT_TYPES = Map.of(
        "css", "text/css; charset=utf-8", "js", "text/javascript; charset=utf-8", "ttf", "font/ttf");

    private final TemplateEngine engine;
    private final Path templates;

    private Gallery(Path templates) throws IOException {
        this.templates = templates;
        Path classes = Files.createTempDirectory("htmxlcars-gallery");
        TemplateEngine compiler = TemplateEngine.create(
            new DirectoryCodeResolver(templates), classes, ContentType.Html, null, Constants.PACKAGE_NAME_PRECOMPILED);
        // Without this, jte sees only the class path of its own class loader.
        compiler.setClassPath(List.of(System.getProperty("java.class.path").split(File.pathSeparator)));
        // All templates at once, also those that no page uses: each has to compile.
        int count = compiler.precompileAll().size();
        System.out.println("compiled " + count + " templates");
        engine = TemplateEngine.createPrecompiled(classes, ContentType.Html);
    }

    public static void main(String[] arguments) throws Exception {
        Gallery gallery = new Gallery(Path.of(arguments[1]));
        if (arguments[0].equals("serve")) {
            gallery.serve(Integer.parseInt(arguments[2]));
        } else {
            gallery.renderAll(Path.of(arguments[2]));
        }
    }

    private String render(String template, Map<String, List<String>> parameters) {
        StringOutput output = new StringOutput();
        engine.render("gallery/" + template + ".kte", parameters, output);
        return output.toString();
    }

    private void renderAll(Path output) throws Exception {
        try (Stream<Path> pages = Files.list(templates.resolve("gallery/pages"))) {
            for (Path page : pages.sorted().toList()) {
                String name = page.getFileName().toString().replace(".kte", "");
                Files.writeString(output.resolve(name + ".html"), render("pages/" + name, Map.of()));
                System.out.println("rendered " + name + ".html");
            }
        }
        // An endpoint that a static page never calls must render, too.
        try (Stream<Path> endpoints = Files.list(templates.resolve("gallery/api"))) {
            endpoints.forEach(endpoint -> render("api/" + endpoint.getFileName().toString().replace(".kte", ""), Map.of()));
        }
        for (String entry : System.getProperty("java.class.path").split(File.pathSeparator)) {
            if (entry.endsWith(".jar")) {
                try (FileSystem files = FileSystems.newFileSystem(Path.of(entry))) {
                    copyAssets(files.getPath(ASSETS), output);
                }
            } else {
                copyAssets(Path.of(entry, ASSETS), output);
            }
        }
    }

    private static void copyAssets(Path assets, Path output) throws IOException {
        if (!Files.exists(assets)) {
            return;
        }
        try (Stream<Path> paths = Files.walk(assets)) {
            for (Path asset : paths.filter(Files::isRegularFile).toList()) {
                Path target = output.resolve(assets.relativize(asset).toString());
                Files.createDirectories(target.getParent());
                Files.write(target, Files.readAllBytes(asset));
            }
        }
    }

    private void serve(int port) throws IOException {
        HttpServer server = HttpServer.create(new InetSocketAddress(port), 0);
        server.setExecutor(Executors.newCachedThreadPool());
        server.createContext("/", exchange -> {
            try (exchange) {
                answer(exchange);
            } catch (RuntimeException exception) {
                exception.printStackTrace();
            }
        });
        server.start();
        System.out.println("gallery on http://localhost:" + port);
    }

    private void answer(HttpExchange exchange) throws IOException {
        URI uri = exchange.getRequestURI();
        recognize(exchange);
        String path = uri.getPath().equals("/") ? "/index.html" : uri.getPath();
if (path.matches("/api/[a-z-]+") && Files.exists(templates.resolve("gallery" + path + ".kte"))) {
            Map<String, List<String>> parameters = new LinkedHashMap<>();
            read(uri.getRawQuery(), parameters);
            read(new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8), parameters);
            send(exchange, 200, "text/html; charset=utf-8", render(path.substring(1), parameters).getBytes(StandardCharsets.UTF_8));
        } else if (path.matches("/[a-z-]+\\.html") && Files.exists(templates.resolve("gallery/pages" + path.replace(".html", ".kte")))) {
            send(exchange, 200, "text/html; charset=utf-8", render("pages" + path.replace(".html", ""), Map.of()).getBytes(StandardCharsets.UTF_8));
        } else {
            sendAsset(exchange, path);
        }
    }

    /** Tells the clients apart by a cookie: unlike a header of htmx, it also comes with a followed link. */
    private static void recognize(HttpExchange exchange) {
        String client = null;
        for (String header : exchange.getRequestHeaders().getOrDefault("Cookie", List.of())) {
            for (String cookie : header.split("; *")) {
                if (cookie.startsWith(CLIENT_COOKIE + "=")) {
                    client = cookie.substring(CLIENT_COOKIE.length() + 1);
                }
            }
        }
        if (client == null) {
            client = UUID.randomUUID().toString();
            exchange.getResponseHeaders().add("Set-Cookie", CLIENT_COOKIE + "=" + client + "; Path=/; HttpOnly; SameSite=Lax");
        }
        Theme.serve(client);
    }

    private static void sendAsset(HttpExchange exchange, String path) throws IOException {
        try (var asset = path.contains("..") || path.endsWith("/") ? null : Gallery.class.getResourceAsStream("/" + ASSETS + path)) {
            if (asset == null) {
                send(exchange, 404, "text/plain", "not found".getBytes(StandardCharsets.UTF_8));
                return;
            }
            String extension = path.substring(path.lastIndexOf('.') + 1);
            send(exchange, 200, CONTENT_TYPES.getOrDefault(extension, "application/octet-stream"), asset.readAllBytes());
        }
    }

    private static void send(HttpExchange exchange, int status, String contentType, byte[] body) throws IOException {
        exchange.getResponseHeaders().set("Content-Type", contentType);
        exchange.sendResponseHeaders(status, body.length == 0 ? -1 : body.length);
        exchange.getResponseBody().write(body);
    }

    private static void read(String encoded, Map<String, List<String>> parameters) {
        if (encoded == null || encoded.isBlank()) {
            return;
        }
        for (String pair : encoded.split("&")) {
            String[] parts = pair.split("=", 2);
            String value = parts.length == 2 ? URLDecoder.decode(parts[1], StandardCharsets.UTF_8) : "";
            parameters.computeIfAbsent(URLDecoder.decode(parts[0], StandardCharsets.UTF_8), key -> new ArrayList<>()).add(value);
        }
    }
}
