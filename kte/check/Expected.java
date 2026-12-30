import gg.jte.ContentType;
import gg.jte.TemplateEngine;
import gg.jte.output.StringOutput;
import gg.jte.resolve.DirectoryCodeResolver;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;

/** Expected.java {templates} {classes} {output}: renders every template in the folder `case`. */
class Expected {
    public static void main(String[] arguments) throws Exception {
        var templates = Path.of(arguments[0]);
        var engine = TemplateEngine.create(new DirectoryCodeResolver(templates), Path.of(arguments[1]), ContentType.Html);
        try (var files = Files.list(templates.resolve("case"))) {
            for (var file : files.sorted().toList()) {
                var name = file.getFileName().toString();
                var output = new StringOutput();
                engine.render("case/" + name, Map.of(), output);
                Files.writeString(Path.of(arguments[2], name.replace(".kte", ".html")), output.toString());
            }
        }
    }
}
