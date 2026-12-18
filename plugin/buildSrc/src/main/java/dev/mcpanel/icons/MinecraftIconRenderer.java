package dev.mcpanel.icons;

import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeSet;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import javax.imageio.ImageIO;

/**
 * Renders 64x64 1-to-1 Minecraft GUI icons (3D isometric blocks, stairs/slabs,
 * shulker boxes, beds, shields, chests, skulls, banners, potions/tinted items,
 * and 2D flat sprites) directly from Mojang's official client JAR assets.
 */
public final class MinecraftIconRenderer {
    public static final int ICON_SIZE = 64;
    private static final int DEFAULT_FOLIAGE_COLOR = 0x71A74D;
    private static final int DEFAULT_GRASS_COLOR = 0x7CBD6B;
    private static final int DEFAULT_BIRCH_COLOR = 0x80A755;
    private static final int DEFAULT_SPRUCE_COLOR = 0x619961;
    private static final int DEFAULT_WATER_COLOR = 0x3F76E4;
    private static final int DEFAULT_POTION_COLOR = 0x385DC6;
    private static final int DEFAULT_LEATHER_COLOR = 0xA06540;

    private final ZipFile jar;
    private final Map<String, Object> modelCache = new HashMap<>();
    private final Map<String, BufferedImage> textureCache = new HashMap<>();

    private MinecraftIconRenderer(ZipFile jar) {
        this.jar = jar;
    }

    public static int renderAll(File clientJar, File outputRoot) throws IOException {
        System.setProperty("java.awt.headless", "true");
        File outDir = new File(outputRoot, "assets/minecraft/rendered");
        if (!outDir.exists() && !outDir.mkdirs()) {
            throw new IOException("Failed to create rendered icon output dir: " + outDir);
        }

        int rendered = 0;
        try (ZipFile zip = new ZipFile(clientJar)) {
            MinecraftIconRenderer renderer = new MinecraftIconRenderer(zip);
            TreeSet<String> itemNames = new TreeSet<>();

            Enumeration<? extends ZipEntry> entries = zip.entries();
            while (entries.hasMoreElements()) {
                String name = entries.nextElement().getName();
                if (name.startsWith("assets/minecraft/items/") && name.endsWith(".json")) {
                    String base = name.substring("assets/minecraft/items/".length(), name.length() - 5);
                    if (!base.contains("/")) {
                        itemNames.add(base);
                    }
                } else if (name.startsWith("assets/minecraft/models/item/") && name.endsWith(".json")) {
                    String base = name.substring("assets/minecraft/models/item/".length(), name.length() - 5);
                    if (!base.contains("/") && !base.startsWith("template_")) {
                        itemNames.add(base);
                    }
                }
            }

            for (String itemName : itemNames) {
                try {
                    BufferedImage icon = renderer.renderItem(itemName);
                    if (icon != null) {
                        ImageIO.write(icon, "PNG", new File(outDir, itemName + ".png"));
                        rendered++;
                    }
                } catch (Exception ignored) {
                    // Skip broken custom/unrenderable item definitions without failing build.
                }
            }
        }
        System.out.println("MinecraftIconRenderer: rendered " + rendered + " 64x64 icons into " + outDir);
        return rendered;
    }

    public BufferedImage renderItem(String itemName) {
        Object itemDef = readJsonEntry("assets/minecraft/items/" + itemName + ".json");
        if (itemDef instanceof Map<?, ?> defMap) {
            Object modelObj = defMap.get("model");
            if (modelObj != null) {
                BufferedImage img = renderItemModelDef(itemName, modelObj);
                if (img != null) {
                    return img;
                }
            }
        }
        BufferedImage legacy = renderModel("minecraft:item/" + itemName, Collections.emptyList(), itemName);
        if (legacy != null) {
            return legacy;
        }
        return renderSimpleFallback(itemName);
    }

    @SuppressWarnings("unchecked")
    private BufferedImage renderItemModelDef(String itemName, Object modelObj) {
        if (!(modelObj instanceof Map<?, ?> rawMap)) {
            return null;
        }
        Map<String, Object> map = (Map<String, Object>) rawMap;
        String type = stripNs(str(map.get("type")));
        switch (type) {
            case "model" -> {
                String modelRef = str(map.get("model"));
                List<Integer> tints = parseTints(map.get("tints"), itemName);
                return renderModel(modelRef, tints, itemName);
            }
            case "special" -> {
                Map<String, Object> special = asMap(map.get("model"));
                String baseRef = str(map.get("base"));
                BufferedImage rendered = renderSpecial(itemName, special, baseRef);
                if (rendered != null) {
                    return rendered;
                }
                return modelRefOrFallback(baseRef, itemName);
            }
            case "condition" -> {
                BufferedImage img = renderItemModelDef(itemName, map.get("on_false"));
                return img != null ? img : renderItemModelDef(itemName, map.get("on_true"));
            }
            case "select" -> {
                Object fallback = map.get("fallback");
                if (fallback != null) {
                    BufferedImage img = renderItemModelDef(itemName, fallback);
                    if (img != null) return img;
                }
                List<Object> cases = asList(map.get("cases"));
                if (!cases.isEmpty()) {
                    Map<String, Object> firstCase = asMap(cases.get(0));
                    return renderItemModelDef(itemName, firstCase.get("model"));
                }
                return null;
            }
            case "range_dispatch" -> {
                Object fallback = map.get("fallback");
                if (fallback != null) {
                    BufferedImage img = renderItemModelDef(itemName, fallback);
                    if (img != null) return img;
                }
                List<Object> entries = asList(map.get("entries"));
                if (!entries.isEmpty()) {
                    Map<String, Object> first = asMap(entries.get(0));
                    return renderItemModelDef(itemName, first.get("model"));
                }
                return null;
            }
            case "composite" -> {
                List<Object> parts = asList(map.get("models"));
                if (parts.isEmpty()) return null;
                BufferedImage composite3d = renderComposite3d(itemName, parts);
                if (composite3d != null) return composite3d;
                BufferedImage canvas = new BufferedImage(ICON_SIZE, ICON_SIZE, BufferedImage.TYPE_INT_ARGB);
                boolean any = false;
                for (Object part : parts) {
                    BufferedImage sub = renderItemModelDef(itemName, part);
                    if (sub != null) {
                        alphaCompositeOver(canvas, sub);
                        any = true;
                    }
                }
                return any ? canvas : null;
            }
            case "bundle/selected_item", "empty" -> {
                return null;
            }
            default -> {
                if (map.containsKey("model")) {
                    return renderModel(str(map.get("model")), Collections.emptyList(), itemName);
                }
                return null;
            }
        }
    }

    private BufferedImage modelRefOrFallback(String baseRef, String itemName) {
        if (baseRef != null && !baseRef.isEmpty()) {
            BufferedImage baseImg = renderModel(baseRef, Collections.emptyList(), itemName);
            if (baseImg != null) return baseImg;
        }
        return renderSimpleFallback(itemName);
    }

    private BufferedImage renderSimpleFallback(String itemName) {
        BufferedImage itemTex = loadTexture("minecraft:item/" + itemName);
        if (itemTex != null) {
            return drawFlatLayers(List.of(itemTex), Collections.emptyList(), 1.0, false);
        }
        BufferedImage blockTex = loadTexture("minecraft:block/" + itemName);
        if (blockTex != null) {
            Canvas3D canvas = new Canvas3D(ICON_SIZE);
            canvas.addUnitCube(blockTex, 0xFFFFFF);
            return canvas.render(30.0, 225.0, 0.0, 0.0, 0.0, 0.0, 0.625, 0.625, 0.625);
        }
        return null;
    }

    private BufferedImage renderSpecial(String itemName, Map<String, Object> special, String baseRef) {
        String sType = stripNs(str(special.get("type")));
        switch (sType) {
            case "shulker_box" -> {
                String texName = stripNs(str(special.get("texture")));
                String path = texName.isEmpty()
                    ? shulkerEntityPath(itemName)
                    : "minecraft:entity/shulker/" + texName;
                BufferedImage tex = loadTexture(path);
                if (tex == null) tex = loadTexture("minecraft:entity/shulker/shulker");
                if (tex == null) return null;
                Canvas3D canvas = new Canvas3D(ICON_SIZE);
                // Bottom base + overlapping lid matching Mojang ShulkerModel
                canvas.addEntityBox(tex, 0, 28, 0, 0, 0, 16, 8, 16, 64, 64, 1.0f);
                canvas.addEntityBox(tex, 0, 0, 0, 4, 0, 16, 12, 16, 64, 64, 1.0f);
                Transform t = guiTransform(baseRef, 30, 225, 0, 0, 0, 0, 0.625);
                return canvas.render(t);
            }
            case "chest" -> {
                String texName = stripNs(str(special.get("texture")));
                String path = texName.isEmpty()
                    ? (itemName.contains("ender") ? "minecraft:entity/chest/ender" : itemName.contains("trapped") ? "minecraft:entity/chest/trapped" : "minecraft:entity/chest/normal")
                    : "minecraft:entity/chest/" + texName;
                BufferedImage tex = loadTexture(path);
                if (tex == null) tex = loadTexture("minecraft:entity/chest/normal");
                if (tex == null) return null;
                Canvas3D canvas = new Canvas3D(ICON_SIZE);
                canvas.addEntityBox(tex, 0, 19, 1, 0, 1, 14, 10, 14, 64, 64, 1.0f);
                canvas.addEntityBox(tex, 0, 0, 1, 9, 1, 14, 5, 14, 64, 64, 1.0f);
                // Gold lock latch on front (-Z / +Z? In entity net front is -Z / +X; place on -Z front)
                canvas.addEntityBox(tex, 0, 0, 7, 7, 0.2, 2, 4, 1, 64, 64, 1.0f);
                Transform t = guiTransform(baseRef, 30, 225, 0, 0, 0, 0, 0.625);
                return canvas.render(t);
            }
            case "bed" -> {
                String texName = stripNs(str(special.get("texture")));
                String color = texName.isEmpty() ? itemName.replace("_bed", "") : texName;
                BufferedImage tex = loadTexture("minecraft:entity/bed/" + color);
                if (tex == null) tex = loadTexture("minecraft:entity/bed/red");
                if (tex == null) return null;
                Canvas3D canvas = new Canvas3D(ICON_SIZE);
                // Mattress head (x 0..16, y 3..9, z 0..16) and foot compressed cleanly into 16x16 footprint
                canvas.addEntityBox(tex, 0, 22, 0, 3, 2, 16, 6, 12, 64, 64, 1.0f);
                canvas.addEntityBox(tex, 0, 0, 0, 3, 8, 16, 6, 6, 64, 64, 1.0f);
                // Wooden corner legs
                canvas.addEntityBox(tex, 50, 0, 0, 0, 2, 3, 3, 3, 64, 64, 1.0f);
                canvas.addEntityBox(tex, 50, 6, 13, 0, 2, 3, 3, 3, 64, 64, 1.0f);
                canvas.addEntityBox(tex, 50, 12, 0, 0, 11, 3, 3, 3, 64, 64, 1.0f);
                canvas.addEntityBox(tex, 50, 18, 13, 0, 11, 3, 3, 3, 64, 64, 1.0f);
                Transform t = guiTransform(baseRef, 30, 225, 0, 0, 0.5, 0, 0.54);
                return canvas.render(t);
            }
            case "shield" -> {
                BufferedImage tex = loadTexture("minecraft:entity/shield/shield_base_nopattern");
                if (tex == null) tex = loadTexture("minecraft:entity/shield/shield_base");
                if (tex == null) return null;
                Canvas3D canvas = new Canvas3D(ICON_SIZE);
                // Upright 12x22 shield plate + handle matching Mojang ShieldModel proportions
                canvas.addEntityBox(tex, 0, 0, 2, -3, 7.5, 12, 22, 1, 64, 64, 1.0f);
                canvas.addEntityBox(tex, 26, 0, 7, 5, 8.5, 2, 6, 3, 64, 64, 1.0f);
                Transform t = new Transform(15, 200, -5, 0, 0, 0, 0.58, 0.58, 0.58);
                return canvas.render(t);
            }
            case "head" -> {
                String kind = stripNs(str(special.get("kind")));
                String path = switch (kind) {
                    case "skeleton" -> "minecraft:entity/skeleton/skeleton";
                    case "wither_skeleton" -> "minecraft:entity/skeleton/wither_skeleton";
                    case "zombie" -> "minecraft:entity/zombie/zombie";
                    case "creeper" -> "minecraft:entity/creeper/creeper";
                    case "piglin" -> "minecraft:entity/piglin/piglin";
                    case "dragon" -> "minecraft:entity/enderdragon/dragon";
                    default -> "minecraft:entity/player/wide/steve";
                };
                BufferedImage tex = loadTexture(path);
                if (tex == null) return null;
                int texH = tex.getHeight();
                Canvas3D canvas = new Canvas3D(ICON_SIZE);
                if ("dragon".equals(kind)) {
                    canvas.addEntityBox(tex, 112, 30, 2, 2, 2, 12, 12, 12, tex.getWidth(), texH, 1.0f);
                } else {
                    canvas.addEntityBox(tex, 0, 0, 4, 4, 4, 8, 8, 8, tex.getWidth(), texH, 1.0f);
                }
                Transform t = guiTransform(baseRef, 30, 225, 0, 0, 0, 0, 1.0);
                return canvas.render(t);
            }
            case "banner" -> {
                String color = stripNs(str(special.get("color")));
                int dyeColor = dyeRgb(color.isEmpty() ? itemName.replace("_banner", "") : color);
                BufferedImage tex = loadTexture("minecraft:entity/banner_base");
                if (tex == null) return null;
                Canvas3D canvas = new Canvas3D(ICON_SIZE);
                // Wood pole & crossbar
                canvas.addEntityBox(tex, 44, 0, 7.2, 0.5, 7.5, 1.6, 15, 1.6, 64, 64, 1.0f);
                canvas.addEntityBox(tex, 0, 42, 3, 14.2, 7.5, 10, 1.3, 1.3, 64, 64, 1.0f);
                // Dyed hanging cloth
                canvas.addEntityBoxTinted(tex, 0, 0, 3.3, 2.2, 8.3, 9.4, 12, 0.8, 64, 64, dyeColor);
                Transform t = guiTransform(baseRef, 12, 200, 0, 0, 0, 0, 0.85);
                return canvas.render(t);
            }
            case "decorated_pot" -> {
                BufferedImage baseTex = loadTexture("minecraft:entity/decorated_pot/decorated_pot_base");
                BufferedImage sideTex = loadTexture("minecraft:entity/decorated_pot/decorated_pot_side");
                if (baseTex == null) return null;
                Canvas3D canvas = new Canvas3D(ICON_SIZE);
                BufferedImage bodyTex = sideTex != null ? sideTex : baseTex;
                canvas.addBoxAllFaces(1, 0, 1, 15, 11.5, 15, bodyTex, 0xFFFFFF);
                canvas.addBoxAllFaces(5, 11.5, 5, 11, 13.5, 11, baseTex, 0xFFFFFF);
                canvas.addBoxAllFaces(4, 13.5, 4, 12, 16, 12, baseTex, 0xFFFFFF);
                Transform t = guiTransform(baseRef, 30, 225, 0, 0, 0, 0, 0.625);
                return canvas.render(t);
            }
            case "conduit" -> {
                BufferedImage tex = loadTexture("minecraft:entity/conduit/base");
                if (tex == null) return null;
                Canvas3D canvas = new Canvas3D(ICON_SIZE);
                canvas.addEntityBox(tex, 0, 0, 5, 5, 5, 6, 6, 6, 32, 16, 1.0f);
                Transform t = guiTransform(baseRef, 30, 225, 0, 0, 0, 0, 0.95);
                return canvas.render(t);
            }
            case "trident" -> {
                BufferedImage tex = loadTexture("minecraft:item/trident");
                return tex != null ? drawFlatLayers(List.of(tex), Collections.emptyList(), 1.0, false) : null;
            }
            case "standing_sign", "hanging_sign" -> {
                BufferedImage tex = loadTexture("minecraft:item/" + itemName);
                return tex != null ? drawFlatLayers(List.of(tex), Collections.emptyList(), 1.0, false) : null;
            }
            default -> {
                return null;
            }
        }
    }

    private BufferedImage renderModel(String modelRef, List<Integer> tints, String itemName) {
        ResolvedModel model = resolveModel(modelRef);
        if (model == null) return null;

        // 2D generated/handheld layers if no 3D cuboid elements exist
        if (model.elements.isEmpty()) {
            List<BufferedImage> layers = new ArrayList<>();
            List<Integer> layerTints = new ArrayList<>();
            for (int i = 0; i < 8; i++) {
                String texRef = model.resolveTexture("layer" + i);
                if (texRef == null) {
                    if (i == 0 && layers.isEmpty()) continue;
                    break;
                }
                BufferedImage tex = loadTexture(texRef);
                if (tex != null) {
                    layers.add(tex);
                    int tint = i < tints.size() ? tints.get(i) : defaultLayerTint(itemName, i);
                    layerTints.add(tint);
                }
            }
            if (!layers.isEmpty()) {
                double scale = (model.hasGuiDisplay && model.guiScaleX > 0) ? model.guiScaleX : 1.0;
                return drawFlatLayers(layers, layerTints, scale, model.isHandheld);
            }
            // Block without elements? Try particle/all texture as full cube
            String particleRef = model.resolveTexture("all");
            if (particleRef == null) particleRef = model.resolveTexture("particle");
            if (particleRef != null) {
                BufferedImage tex = loadTexture(particleRef);
                if (tex != null) {
                    Canvas3D canvas = new Canvas3D(ICON_SIZE);
                    canvas.addUnitCube(tex, defaultBlockTint(itemName));
                    return canvas.render(30, 225, 0, 0, 0, 0, 0.625, 0.625, 0.625);
                }
            }
            return null;
        }

        // Render 3D cuboid elements matching Minecraft's model JSON
        Canvas3D canvas = new Canvas3D(ICON_SIZE);
        addModelElementsToCanvas(canvas, model, tints, itemName, new double[] { 0, 0, 0 }, new double[] { 1, 1, 1 });

        return canvas.render(
            model.guiRotX, model.guiRotY, model.guiRotZ,
            model.guiTransX, model.guiTransY, model.guiTransZ,
            model.guiScaleX, model.guiScaleY, model.guiScaleZ
        );
    }

    private BufferedImage renderComposite3d(String itemName, List<Object> parts) {
        List<ResolvedModel> models = new ArrayList<>(parts.size());
        List<List<Integer>> partTints = new ArrayList<>(parts.size());
        List<double[]> partTranslations = new ArrayList<>(parts.size());
        List<double[]> partScales = new ArrayList<>(parts.size());

        for (Object partObj : parts) {
            Map<String, Object> part = asMap(partObj);
            if (!"model".equals(stripNs(str(part.get("type"))))) {
                return null;
            }
            ResolvedModel resolved = resolveModel(str(part.get("model")));
            if (resolved == null || resolved.elements.isEmpty()) {
                return null;
            }
            models.add(resolved);
            partTints.add(parseTints(part.get("tints"), itemName));
            Map<String, Object> xform = asMap(part.get("transformation"));
            double[] trans = vec3(xform.get("translation"), 0, 0, 0);
            partTranslations.add(new double[] { trans[0] * 16.0, trans[1] * 16.0, trans[2] * 16.0 });
            partScales.add(vec3(xform.get("scale"), 1, 1, 1));
        }
        if (models.isEmpty()) return null;

        Canvas3D canvas = new Canvas3D(ICON_SIZE);
        for (int i = 0; i < models.size(); i++) {
            addModelElementsToCanvas(
                canvas,
                models.get(i),
                partTints.get(i),
                itemName,
                partTranslations.get(i),
                partScales.get(i)
            );
        }
        ResolvedModel primary = models.get(0);
        return canvas.render(
            primary.guiRotX, primary.guiRotY, primary.guiRotZ,
            primary.guiTransX, primary.guiTransY, primary.guiTransZ,
            primary.guiScaleX, primary.guiScaleY, primary.guiScaleZ
        );
    }

    private void addModelElementsToCanvas(
        Canvas3D canvas,
        ResolvedModel model,
        List<Integer> tints,
        String itemName,
        double[] partTrans,
        double[] partScale
    ) {
        for (Map<String, Object> el : model.elements) {
            double[] rawFrom = vec3(el.get("from"), 0, 0, 0);
            double[] rawTo = vec3(el.get("to"), 16, 16, 16);
            double[] from = new double[] {
                rawFrom[0] * partScale[0] + partTrans[0],
                rawFrom[1] * partScale[1] + partTrans[1],
                rawFrom[2] * partScale[2] + partTrans[2]
            };
            double[] to = new double[] {
                rawTo[0] * partScale[0] + partTrans[0],
                rawTo[1] * partScale[1] + partTrans[1],
                rawTo[2] * partScale[2] + partTrans[2]
            };
            Map<String, Object> rawRot = asMap(el.get("rotation"));
            Map<String, Object> rot = rawRot;
            if (!rawRot.isEmpty() && (partTrans[0] != 0 || partTrans[1] != 0 || partTrans[2] != 0 || partScale[0] != 1 || partScale[1] != 1 || partScale[2] != 1)) {
                double[] rawOrigin = vec3(rawRot.get("origin"), 8, 8, 8);
                Map<String, Object> shiftedRot = new LinkedHashMap<>(rawRot);
                shiftedRot.put("origin", List.of(
                    rawOrigin[0] * partScale[0] + partTrans[0],
                    rawOrigin[1] * partScale[1] + partTrans[1],
                    rawOrigin[2] * partScale[2] + partTrans[2]
                ));
                rot = shiftedRot;
            }
            Map<String, Object> faces = asMap(el.get("faces"));
            if (faces.isEmpty()) continue;

            for (Map.Entry<String, Object> fe : faces.entrySet()) {
                FaceDir dir = FaceDir.fromName(fe.getKey());
                if (dir == null) continue;
                Map<String, Object> f = asMap(fe.getValue());
                String texRef = model.resolveTexture(str(f.get("texture")));
                BufferedImage tex = loadTexture(texRef);
                if (tex == null) continue;

                int tintIndex = intOr(f.get("tintindex"), -1);
                int tintRgb = 0xFFFFFF;
                if (tintIndex >= 0) {
                    tintRgb = tintIndex < tints.size() ? tints.get(tintIndex) : defaultBlockTint(itemName);
                }

                double[] uv = uvRect(f.get("uv"), dir, rawFrom, rawTo);
                int uvRot = intOr(f.get("rotation"), 0);
                canvas.addCuboidFace(from, to, dir, tex, uv, uvRot, tintRgb, rot);
            }
        }
    }

    private ResolvedModel resolveModel(String rawRef) {
        if (rawRef == null || rawRef.isEmpty()) return null;
        String path = normalizeModelPath(rawRef);

        ResolvedModel result = new ResolvedModel();
        List<Map<String, Object>> chain = new ArrayList<>();
        String cursor = path;
        int guard = 0;
        while (cursor != null && !cursor.isEmpty() && guard++ < 24) {
            Object obj = readJsonEntry("assets/minecraft/models/" + cursor + ".json");
            if (!(obj instanceof Map<?, ?> rawMap)) break;
            @SuppressWarnings("unchecked")
            Map<String, Object> map = (Map<String, Object>) rawMap;
            chain.add(map);
            if ("item/handheld".equals(cursor) || "minecraft:item/handheld".equals(str(map.get("parent")))) {
                result.isHandheld = true;
            }
            String parent = str(map.get("parent"));
            cursor = (parent == null || parent.isEmpty()) ? null : normalizeModelPath(parent);
        }
        if (chain.isEmpty()) return null;

        // Walk root -> child so child overrides parent
        for (int i = chain.size() - 1; i >= 0; i--) {
            Map<String, Object> m = chain.get(i);
            Map<String, Object> tex = asMap(m.get("textures"));
            for (Map.Entry<String, Object> e : tex.entrySet()) {
                result.textures.put(e.getKey(), str(e.getValue()));
            }
            List<Object> elems = asList(m.get("elements"));
            if (!elems.isEmpty()) {
                result.elements.clear();
                for (Object el : elems) {
                    result.elements.add(asMap(el));
                }
            }
            Map<String, Object> display = asMap(m.get("display"));
            Map<String, Object> gui = asMap(display.get("gui"));
            if (!gui.isEmpty()) {
                result.hasGuiDisplay = true;
                if (gui.containsKey("rotation")) {
                    double[] r = vec3(gui.get("rotation"), 30, 225, 0);
                    result.guiRotX = r[0]; result.guiRotY = r[1]; result.guiRotZ = r[2];
                }
                if (gui.containsKey("translation")) {
                    double[] tr = vec3(gui.get("translation"), 0, 0, 0);
                    result.guiTransX = tr[0]; result.guiTransY = tr[1]; result.guiTransZ = tr[2];
                }
                if (gui.containsKey("scale")) {
                    double[] sc = vec3(gui.get("scale"), 1, 1, 1);
                    result.guiScaleX = sc[0]; result.guiScaleY = sc[1]; result.guiScaleZ = sc[2];
                }
            }
        }
        return result;
    }

    private Transform guiTransform(
        String baseRef,
        double defRx, double defRy, double defRz,
        double defTx, double defTy, double defTz,
        double defScale
    ) {
        ResolvedModel m = baseRef != null && !baseRef.isEmpty() ? resolveModel(baseRef) : null;
        if (m != null && !Double.isNaN(m.guiRotX)) {
            return new Transform(m.guiRotX, m.guiRotY, m.guiRotZ, m.guiTransX, m.guiTransY, m.guiTransZ, m.guiScaleX, m.guiScaleY, m.guiScaleZ);
        }
        return new Transform(defRx, defRy, defRz, defTx, defTy, defTz, defScale, defScale, defScale);
    }

    private BufferedImage loadTexture(String ref) {
        if (ref == null || ref.isEmpty()) return null;
        String norm = ref.startsWith("minecraft:") ? ref.substring("minecraft:".length()) : ref;
        if (textureCache.containsKey(norm)) {
            return textureCache.get(norm);
        }
        String zipPath = "assets/minecraft/textures/" + norm + ".png";
        ZipEntry entry = jar.getEntry(zipPath);
        if (entry == null) {
            textureCache.put(norm, null);
            return null;
        }
        try (InputStream is = jar.getInputStream(entry)) {
            BufferedImage img = ImageIO.read(new ByteArrayInputStream(is.readAllBytes()));
            if (img == null) {
                textureCache.put(norm, null);
                return null;
            }
            // Crop animated strip sprites (e.g. magma, prismarine, seagrass, portal) to frame 0 (top W x W square)
            if (img.getHeight() > img.getWidth() && img.getHeight() % img.getWidth() == 0 && !norm.startsWith("entity/")) {
                img = img.getSubimage(0, 0, img.getWidth(), img.getWidth());
            }
            BufferedImage argb = new BufferedImage(img.getWidth(), img.getHeight(), BufferedImage.TYPE_INT_ARGB);
            argb.getGraphics().drawImage(img, 0, 0, null);
            textureCache.put(norm, argb);
            return argb;
        } catch (IOException e) {
            textureCache.put(norm, null);
            return null;
        }
    }

    private Object readJsonEntry(String zipPath) {
        if (modelCache.containsKey(zipPath)) {
            return modelCache.get(zipPath);
        }
        ZipEntry entry = jar.getEntry(zipPath);
        if (entry == null) {
            modelCache.put(zipPath, null);
            return null;
        }
        try (InputStream is = jar.getInputStream(entry)) {
            String text = new String(is.readAllBytes(), StandardCharsets.UTF_8);
            Object parsed = JsonParser.parse(text);
            modelCache.put(zipPath, parsed);
            return parsed;
        } catch (Exception e) {
            modelCache.put(zipPath, null);
            return null;
        }
    }

    private BufferedImage drawFlatLayers(List<BufferedImage> layers, List<Integer> tints, double scale, boolean handheld) {
        BufferedImage out = new BufferedImage(ICON_SIZE, ICON_SIZE, BufferedImage.TYPE_INT_ARGB);
        double clampedScale = scale > 0.05 && scale <= 1.25 ? scale : 1.0;
        int drawSize = Math.max(16, (int) Math.round(ICON_SIZE * clampedScale));
        int offset = (ICON_SIZE - drawSize) / 2;

        for (int idx = 0; idx < layers.size(); idx++) {
            BufferedImage src = layers.get(idx);
            int tint = idx < tints.size() ? tints.get(idx) : 0xFFFFFF;
            int w = src.getWidth();
            int h = src.getHeight();
            for (int py = 0; py < drawSize; py++) {
                int sy = Math.min(h - 1, (py * h) / drawSize);
                int dy = offset + py;
                if (dy < 0 || dy >= ICON_SIZE) continue;
                for (int px = 0; px < drawSize; px++) {
                    int sx = Math.min(w - 1, (px * w) / drawSize);
                    int dx = offset + px;
                    if (dx < 0 || dx >= ICON_SIZE) continue;
                    int argb = applyTint(src.getRGB(sx, sy), tint, 1.0f);
                    int a = (argb >>> 24) & 0xFF;
                    if (a > 0) {
                        out.setRGB(dx, dy, blendPixel(out.getRGB(dx, dy), argb));
                    }
                }
            }
        }
        return out;
    }

    private List<Integer> parseTints(Object rawTints, String itemName) {
        List<Object> list = asList(rawTints);
        if (list.isEmpty()) return Collections.emptyList();
        List<Integer> out = new ArrayList<>();
        for (Object item : list) {
            Map<String, Object> m = asMap(item);
            String type = stripNs(str(m.get("type")));
            if (m.containsKey("value")) {
                out.add(parseColorValue(m.get("value"), 0xFFFFFF));
            } else if ("grass".equals(type)) {
                out.add(DEFAULT_GRASS_COLOR);
            } else if ("foliage".equals(type)) {
                out.add(defaultBlockTint(itemName));
            } else if (m.containsKey("default")) {
                out.add(parseColorValue(m.get("default"), 0xFFFFFF));
            } else if ("potion".equals(type)) {
                out.add(DEFAULT_POTION_COLOR);
            } else if ("dye".equals(type)) {
                out.add(DEFAULT_LEATHER_COLOR);
            } else {
                out.add(0xFFFFFF);
            }
        }
        return out;
    }

    private static int parseColorValue(Object val, int fallback) {
        if (val instanceof Number num) {
            return num.intValue() & 0xFFFFFF;
        }
        if (val instanceof List<?> arr && arr.size() >= 3) {
            float r = ((Number) arr.get(0)).floatValue();
            float g = ((Number) arr.get(1)).floatValue();
            float b = ((Number) arr.get(2)).floatValue();
            int ir = Math.max(0, Math.min(255, Math.round(r * 255f)));
            int ig = Math.max(0, Math.min(255, Math.round(g * 255f)));
            int ib = Math.max(0, Math.min(255, Math.round(b * 255f)));
            return (ir << 16) | (ig << 8) | ib;
        }
        return fallback;
    }

    private static int defaultLayerTint(String itemName, int layer) {
        if (layer == 0 && itemName.startsWith("leather_")) return DEFAULT_LEATHER_COLOR;
        if (layer == 0 && (itemName.contains("potion") || itemName.equals("tipped_arrow"))) return DEFAULT_POTION_COLOR;
        return 0xFFFFFF;
    }

    private static int defaultBlockTint(String name) {
        if (name.contains("spruce")) return DEFAULT_SPRUCE_COLOR;
        if (name.contains("birch")) return DEFAULT_BIRCH_COLOR;
        if (name.contains("water")) return DEFAULT_WATER_COLOR;
        if (name.contains("grass") || name.contains("fern") || name.contains("sugar_cane") || name.contains("vine") || name.contains("lily_pad")) {
            return DEFAULT_GRASS_COLOR;
        }
        if (name.contains("leaves")) return DEFAULT_FOLIAGE_COLOR;
        return 0xFFFFFF;
    }

    private static String shulkerEntityPath(String itemName) {
        if ("shulker_box".equals(itemName)) return "minecraft:entity/shulker/shulker";
        String color = itemName.replace("_shulker_box", "");
        return "minecraft:entity/shulker/shulker_" + color;
    }

    private static int dyeRgb(String color) {
        return switch (color) {
            case "white" -> 0xF9FFFE;
            case "orange" -> 0xF9801D;
            case "magenta" -> 0xC74EBD;
            case "light_blue" -> 0x3AB3DA;
            case "yellow" -> 0xFED83D;
            case "lime" -> 0x80C71F;
            case "pink" -> 0xF38BAA;
            case "gray" -> 0x474F52;
            case "light_gray" -> 0x9D9D97;
            case "cyan" -> 0x169C9C;
            case "purple" -> 0x8932B8;
            case "blue" -> 0x3C44AA;
            case "brown" -> 0x835432;
            case "green" -> 0x5E7C16;
            case "red" -> 0xB02E26;
            case "black" -> 0x1D1D21;
            default -> 0xFFFFFF;
        };
    }

    private static double[] uvRect(Object rawUv, FaceDir dir, double[] from, double[] to) {
        if (rawUv instanceof List<?> arr && arr.size() >= 4) {
            return new double[] {
                ((Number) arr.get(0)).doubleValue(),
                ((Number) arr.get(1)).doubleValue(),
                ((Number) arr.get(2)).doubleValue(),
                ((Number) arr.get(3)).doubleValue()
            };
        }
        return switch (dir) {
            case UP -> new double[] { from[0], from[2], to[0], to[2] };
            case DOWN -> new double[] { from[0], 16 - to[2], to[0], 16 - from[2] };
            case NORTH -> new double[] { 16 - to[0], 16 - to[1], 16 - from[0], 16 - from[1] };
            case SOUTH -> new double[] { from[0], 16 - to[1], to[0], 16 - from[1] };
            case WEST -> new double[] { from[2], 16 - to[1], to[2], 16 - from[1] };
            case EAST -> new double[] { 16 - to[2], 16 - to[1], 16 - from[2], 16 - from[1] };
        };
    }

    private static String normalizeModelPath(String ref) {
        String s = ref.startsWith("minecraft:") ? ref.substring("minecraft:".length()) : ref;
        if (s.startsWith("models/")) s = s.substring("models/".length());
        return s;
    }

    private static String stripNs(String ref) {
        if (ref == null) return "";
        return ref.startsWith("minecraft:") ? ref.substring("minecraft:".length()) : ref;
    }

    private static String str(Object o) {
        return o instanceof String s ? s : "";
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> asMap(Object o) {
        return o instanceof Map<?, ?> m ? (Map<String, Object>) m : Collections.emptyMap();
    }

    @SuppressWarnings("unchecked")
    private static List<Object> asList(Object o) {
        return o instanceof List<?> l ? (List<Object>) l : Collections.emptyList();
    }

    private static int intOr(Object o, int def) {
        return o instanceof Number n ? n.intValue() : def;
    }

    private static double[] vec3(Object o, double x, double y, double z) {
        if (o instanceof List<?> l && l.size() >= 3) {
            return new double[] {
                ((Number) l.get(0)).doubleValue(),
                ((Number) l.get(1)).doubleValue(),
                ((Number) l.get(2)).doubleValue()
            };
        }
        return new double[] { x, y, z };
    }

    private static int applyTint(int argb, int tintRgb, float shade) {
        int a = (argb >>> 24) & 0xFF;
        if (a == 0) return 0;
        int r = (argb >>> 16) & 0xFF;
        int g = (argb >>> 8) & 0xFF;
        int b = argb & 0xFF;
        int tr = (tintRgb >>> 16) & 0xFF;
        int tg = (tintRgb >>> 8) & 0xFF;
        int tb = tintRgb & 0xFF;
        int nr = Math.min(255, Math.round((r * tr / 255f) * shade));
        int ng = Math.min(255, Math.round((g * tg / 255f) * shade));
        int nb = Math.min(255, Math.round((b * tb / 255f) * shade));
        return (a << 24) | (nr << 16) | (ng << 8) | nb;
    }

    private static int blendPixel(int dstArgb, int srcArgb) {
        int sa = (srcArgb >>> 24) & 0xFF;
        if (sa == 255 || ((dstArgb >>> 24) & 0xFF) == 0) return srcArgb;
        if (sa == 0) return dstArgb;
        int da = (dstArgb >>> 24) & 0xFF;
        float fs = sa / 255f;
        float fd = (da / 255f) * (1f - fs);
        float fa = fs + fd;
        if (fa <= 0f) return 0;
        int r = Math.min(255, Math.round((((srcArgb >>> 16) & 0xFF) * fs + ((dstArgb >>> 16) & 0xFF) * fd) / fa));
        int g = Math.min(255, Math.round((((srcArgb >>> 8) & 0xFF) * fs + ((dstArgb >>> 8) & 0xFF) * fd) / fa));
        int b = Math.min(255, Math.round(((srcArgb & 0xFF) * fs + (dstArgb & 0xFF) * fd) / fa));
        int a = Math.min(255, Math.round(fa * 255f));
        return (a << 24) | (r << 16) | (g << 8) | b;
    }

    private static void alphaCompositeOver(BufferedImage dst, BufferedImage src) {
        int w = Math.min(dst.getWidth(), src.getWidth());
        int h = Math.min(dst.getHeight(), src.getHeight());
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int s = src.getRGB(x, y);
                if (((s >>> 24) & 0xFF) > 0) {
                    dst.setRGB(x, y, blendPixel(dst.getRGB(x, y), s));
                }
            }
        }
    }

    private static final class ResolvedModel {
        final Map<String, String> textures = new HashMap<>();
        final List<Map<String, Object>> elements = new ArrayList<>();
        boolean isHandheld = false;
        boolean hasGuiDisplay = false;
        double guiRotX = 30, guiRotY = 225, guiRotZ = 0;
        double guiTransX = 0, guiTransY = 0, guiTransZ = 0;
        double guiScaleX = 0.625, guiScaleY = 0.625, guiScaleZ = 0.625;

        String resolveTexture(String key) {
            if (key == null || key.isEmpty()) return null;
            String cur = key.startsWith("#") ? key : textures.get(key);
            if (cur == null && !key.startsWith("#") && (key.contains("/") || key.contains(":"))) {
                return key;
            }
            int guard = 0;
            while (cur != null && cur.startsWith("#") && guard++ < 16) {
                cur = textures.get(cur.substring(1));
            }
            return (cur == null || cur.startsWith("#")) ? null : cur;
        }
    }

    private enum FaceDir {
        UP, DOWN, NORTH, SOUTH, WEST, EAST;

        static FaceDir fromName(String s) {
            return switch (s.toLowerCase(Locale.ROOT)) {
                case "up" -> UP;
                case "down" -> DOWN;
                case "north" -> NORTH;
                case "south" -> SOUTH;
                case "west" -> WEST;
                case "east" -> EAST;
                default -> null;
            };
        }
    }

    private record Transform(
        double rx, double ry, double rz,
        double tx, double ty, double tz,
        double sx, double sy, double sz
    ) {}

    private static final class Quad {
        final double[][] verts; // 4 corners (x,y,z) in model space 0..16
        final BufferedImage tex;
        final double u0, v0, u1, v1;
        final int uvRot;
        final int tintRgb;
        final double baseShade;
        final double texScaleW, texScaleH;

        Quad(double[][] verts, BufferedImage tex, double u0, double v0, double u1, double v1,
             double texScaleW, double texScaleH, int uvRot, int tintRgb, double baseShade) {
            this.verts = verts;
            this.tex = tex;
            this.u0 = u0; this.v0 = v0; this.u1 = u1; this.v1 = v1;
            this.texScaleW = texScaleW;
            this.texScaleH = texScaleH;
            this.uvRot = uvRot;
            this.tintRgb = tintRgb;
            this.baseShade = baseShade;
        }
    }

    private static final class Canvas3D {
        private final int size;
        private final List<Quad> quads = new ArrayList<>();

        Canvas3D(int size) {
            this.size = size;
        }

        void addUnitCube(BufferedImage tex, int tintRgb) {
            double[] from = { 0, 0, 0 };
            double[] to = { 16, 16, 16 };
            for (FaceDir dir : FaceDir.values()) {
                double[] uv = uvRect(null, dir, from, to);
                addCuboidFace(from, to, dir, tex, uv, 0, tintRgb, Collections.emptyMap());
            }
        }

        void addBoxAllFaces(double x0, double y0, double z0, double x1, double y1, double z1,
                            BufferedImage tex, int tintRgb) {
            double[] from = { x0, y0, z0 };
            double[] to = { x1, y1, z1 };
            for (FaceDir dir : FaceDir.values()) {
                double[] uv = uvRect(null, dir, from, to);
                addCuboidFace(from, to, dir, tex, uv, 0, tintRgb, Collections.emptyMap());
            }
        }

        void addEntityBox(BufferedImage tex, double u, double v, double ox, double oy, double oz,
                          double dx, double dy, double dz, double texW, double texH, float shadeScale) {
            addEntityBoxInternal(tex, u, v, ox, oy, oz, dx, dy, dz, texW, texH, 0xFFFFFF, shadeScale);
        }

        void addEntityBoxTinted(BufferedImage tex, double u, double v, double ox, double oy, double oz,
                                double dx, double dy, double dz, double texW, double texH, int tintRgb) {
            addEntityBoxInternal(tex, u, v, ox, oy, oz, dx, dy, dz, texW, texH, tintRgb, 1.0f);
        }

        private void addEntityBoxInternal(BufferedImage tex, double u, double v, double ox, double oy, double oz,
                                          double dx, double dy, double dz, double texW, double texH,
                                          int tintRgb, float shadeScale) {
            double[] from = { ox, oy, oz };
            double[] to = { ox + dx, oy + dy, oz + dz };
            // Mojang entity texture box UV net mapped onto model faces
            addEntityFace(from, to, FaceDir.UP, tex, u + dz, v, u + dz + dx, v + dz, texW, texH, tintRgb, 1.0 * shadeScale);
            addEntityFace(from, to, FaceDir.DOWN, tex, u + dz + dx, v, u + dz + dx + dx, v + dz, texW, texH, tintRgb, 0.50 * shadeScale);
            addEntityFace(from, to, FaceDir.EAST, tex, u, v + dz, u + dz, v + dz + dy, texW, texH, tintRgb, 0.65 * shadeScale);
            addEntityFace(from, to, FaceDir.NORTH, tex, u + dz, v + dz, u + dz + dx, v + dz + dy, texW, texH, tintRgb, 0.85 * shadeScale);
            addEntityFace(from, to, FaceDir.WEST, tex, u + dz + dx, v + dz, u + dz + dx + dz, v + dz + dy, texW, texH, tintRgb, 0.65 * shadeScale);
            addEntityFace(from, to, FaceDir.SOUTH, tex, u + dz + dx + dz, v + dz, u + dz + dx + dz + dx, v + dz + dy, texW, texH, tintRgb, 0.85 * shadeScale);
        }

        private void addEntityFace(double[] from, double[] to, FaceDir dir, BufferedImage tex,
                                   double u0, double v0, double u1, double v1,
                                   double texW, double texH, int tintRgb, double shade) {
            double[][] verts = faceCorners(from, to, dir);
            quads.add(new Quad(verts, tex, u0, v0, u1, v1, texW, texH, 0, tintRgb, shade));
        }

        void addCuboidFace(double[] from, double[] to, FaceDir dir, BufferedImage tex,
                           double[] uv, int uvRot, int tintRgb, Map<String, Object> rot) {
            double[][] verts = faceCorners(from, to, dir);
            if (!rot.isEmpty()) {
                double angle = ((Number) rot.getOrDefault("angle", 0)).doubleValue();
                if (angle != 0.0) {
                    String axis = str(rot.get("axis"));
                    double[] origin = vec3(rot.get("origin"), 8, 8, 8);
                    boolean rescale = Boolean.TRUE.equals(rot.get("rescale"));
                    double rad = Math.toRadians(angle);
                    double c = Math.cos(rad);
                    double s = Math.sin(rad);
                    double factor = rescale ? 1.0 / Math.max(Math.abs(c), Math.abs(s)) : 1.0;
                    for (double[] v : verts) {
                        double px = v[0] - origin[0];
                        double py = v[1] - origin[1];
                        double pz = v[2] - origin[2];
                        switch (axis) {
                            case "x" -> {
                                double ny = py * c - pz * s;
                                double nz = py * s + pz * c;
                                py = ny * factor; pz = nz * factor;
                            }
                            case "y" -> {
                                double nx = px * c + pz * s;
                                double nz = -px * s + pz * c;
                                px = nx * factor; pz = nz * factor;
                            }
                            case "z" -> {
                                double nx = px * c - py * s;
                                double ny = px * s + py * c;
                                px = nx * factor; py = ny * factor;
                            }
                            default -> {}
                        }
                        v[0] = px + origin[0];
                        v[1] = py + origin[1];
                        v[2] = pz + origin[2];
                    }
                }
            }
            double shade = switch (dir) {
                case UP -> 1.0;
                case NORTH, SOUTH -> 0.82;
                case EAST, WEST -> 0.65;
                case DOWN -> 0.50;
            };
            quads.add(new Quad(verts, tex, uv[0], uv[1], uv[2], uv[3], 16.0, 16.0, uvRot, tintRgb, shade));
        }

        private static double[][] faceCorners(double[] from, double[] to, FaceDir dir) {
            double x0 = from[0], y0 = from[1], z0 = from[2];
            double x1 = to[0], y1 = to[1], z1 = to[2];
            // Corners in order: top-left (u0,v0), top-right (u1,v0), bottom-right (u1,v1), bottom-left (u0,v1)
            return switch (dir) {
                case UP -> new double[][] { { x0, y1, z0 }, { x1, y1, z0 }, { x1, y1, z1 }, { x0, y1, z1 } };
                case DOWN -> new double[][] { { x0, y0, z1 }, { x1, y0, z1 }, { x1, y0, z0 }, { x0, y0, z0 } };
                case NORTH -> new double[][] { { x1, y1, z0 }, { x0, y1, z0 }, { x0, y0, z0 }, { x1, y0, z0 } };
                case SOUTH -> new double[][] { { x0, y1, z1 }, { x1, y1, z1 }, { x1, y0, z1 }, { x0, y0, z1 } };
                case WEST -> new double[][] { { x0, y1, z0 }, { x0, y1, z1 }, { x0, y0, z1 }, { x0, y0, z0 } };
                case EAST -> new double[][] { { x1, y1, z1 }, { x1, y1, z0 }, { x1, y0, z0 }, { x1, y0, z1 } };
            };
        }

        BufferedImage render(Transform t) {
            return render(t.rx, t.ry, t.rz, t.tx, t.ty, t.tz, t.sx, t.sy, t.sz);
        }

        BufferedImage render(double rxDeg, double ryDeg, double rzDeg,
                             double tx, double ty, double tz,
                             double sx, double sy, double sz) {
            BufferedImage out = new BufferedImage(size, size, BufferedImage.TYPE_INT_ARGB);
            double[] zBuf = new double[size * size];
            Arrays.fill(zBuf, -1e9);

            double rx = Math.toRadians(rxDeg);
            double ry = Math.toRadians(ryDeg);
            double rz = Math.toRadians(rzDeg);
            double cx = Math.cos(rx), sxr = Math.sin(rx);
            double cy = Math.cos(ry), syr = Math.sin(ry);
            double cz = Math.cos(rz), szr = Math.sin(rz);

            double pixelsPerUnit = size / 16.5;
            double half = size / 2.0;

            for (Quad q : quads) {
                double[][] p = new double[4][3];
                for (int i = 0; i < 4; i++) {
                    double vx = (q.verts[i][0] - 8.0) * sx;
                    double vy = (q.verts[i][1] - 8.0) * sy;
                    double vz = (q.verts[i][2] - 8.0) * sz;

                    // Y then X then Z rotation -> upright isometric GUI pose
                    double yx = vx * cy + vz * syr;
                    double yy = vy;
                    double yz = -vx * syr + vz * cy;

                    double xx = yx;
                    double xy = yy * cx - yz * sxr;
                    double xz = yy * sxr + yz * cx;

                    double zx = xx * cz - xy * szr;
                    double zy = xx * szr + xy * cz;
                    double zz = xz;

                    p[i][0] = half + (zx + tx) * pixelsPerUnit;
                    p[i][1] = half - (zy + ty) * pixelsPerUnit;
                    p[i][2] = zz + tz;
                }

                // Back-face cull in screen space (shoelace area)
                double cross = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                             - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
                if (cross <= 0.001) {
                    // Check opposite triangle winding for thin double-sided geometry or culled backs
                    continue;
                }

                double[][] uvPts = rotatedUvCorners(q.u0, q.v0, q.u1, q.v1, q.uvRot);
                rasterizeTri(out, zBuf, p[0], p[1], p[2], uvPts[0], uvPts[1], uvPts[2], q);
                rasterizeTri(out, zBuf, p[0], p[2], p[3], uvPts[0], uvPts[2], uvPts[3], q);
            }
            return out;
        }

        private static double[][] rotatedUvCorners(double u0, double v0, double u1, double v1, int rot) {
            double[][] base = { { u0, v0 }, { u1, v0 }, { u1, v1 }, { u0, v1 } };
            int steps = ((rot % 360) + 360) % 360 / 90;
            if (steps == 0) return base;
            double[][] res = new double[4][2];
            for (int i = 0; i < 4; i++) {
                res[i] = base[(i + 4 - steps) % 4];
            }
            return res;
        }

        private void rasterizeTri(BufferedImage out, double[] zBuf,
                                  double[] a, double[] b, double[] c,
                                  double[] uva, double[] uvb, double[] uvc, Quad q) {
            int minX = Math.max(0, (int) Math.floor(Math.min(a[0], Math.min(b[0], c[0]))));
            int maxX = Math.min(size - 1, (int) Math.ceil(Math.max(a[0], Math.max(b[0], c[0]))));
            int minY = Math.max(0, (int) Math.floor(Math.min(a[1], Math.min(b[1], c[1]))));
            int maxY = Math.min(size - 1, (int) Math.ceil(Math.max(a[1], Math.max(b[1], c[1]))));

            double denom = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            if (Math.abs(denom) < 1e-6) return;

            int tw = q.tex.getWidth();
            int th = q.tex.getHeight();
            for (int py = minY; py <= maxY; py++) {
                double sy = py + 0.5;
                for (int px = minX; px <= maxX; px++) {
                    double sx = px + 0.5;
                    double w0 = ((b[1] - c[1]) * (sx - c[0]) + (c[0] - b[0]) * (sy - c[1])) / denom;
                    double w1 = ((c[1] - a[1]) * (sx - c[0]) + (a[0] - c[0]) * (sy - c[1])) / denom;
                    double w2 = 1.0 - w0 - w1;
                    if (w0 < -0.002 || w1 < -0.002 || w2 < -0.002) continue;

                    double z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                    int idx = py * size + px;
                    if (z <= zBuf[idx]) continue;

                    double u = w0 * uva[0] + w1 * uvb[0] + w2 * uvc[0];
                    double v = w0 * uva[1] + w1 * uvb[1] + w2 * uvc[1];
                    int tx = Math.max(0, Math.min(tw - 1, (int) Math.floor((u / q.texScaleW) * tw)));
                    int ty = Math.max(0, Math.min(th - 1, (int) Math.floor((v / q.texScaleH) * th)));

                    int texArgb = q.tex.getRGB(tx, ty);
                    int alpha = (texArgb >>> 24) & 0xFF;
                    if (alpha < 16) continue;

                    int shaded = applyTint(texArgb, q.tintRgb, (float) q.baseShade);
                    if (alpha == 255) {
                        zBuf[idx] = z;
                        out.setRGB(px, py, shaded);
                    } else {
                        out.setRGB(px, py, blendPixel(out.getRGB(px, py), shaded));
                        if (alpha >= 200) zBuf[idx] = z;
                    }
                }
            }
        }
    }

    /** Tiny self-contained JSON parser so buildSrc has zero external dependencies. */
    private static final class JsonParser {
        private final String src;
        private int pos = 0;

        private JsonParser(String src) {
            this.src = src;
        }

        static Object parse(String s) {
            return new JsonParser(s).readValue();
        }

        private void skipWs() {
            while (pos < src.length()) {
                char ch = src.charAt(pos);
                if (ch == ' ' || ch == '\t' || ch == '\r' || ch == '\n') pos++;
                else break;
            }
        }

        private Object readValue() {
            skipWs();
            if (pos >= src.length()) return null;
            char ch = src.charAt(pos);
            return switch (ch) {
                case '{' -> readObject();
                case '[' -> readArray();
                case '"' -> readString();
                case 't' -> { pos += 4; yield Boolean.TRUE; }
                case 'f' -> { pos += 5; yield Boolean.FALSE; }
                case 'n' -> { pos += 4; yield null; }
                default -> readNumber();
            };
        }

        private Map<String, Object> readObject() {
            pos++; // '{'
            Map<String, Object> map = new LinkedHashMap<>();
            skipWs();
            if (pos < src.length() && src.charAt(pos) == '}') {
                pos++;
                return map;
            }
            while (pos < src.length()) {
                skipWs();
                String key = readString();
                skipWs();
                if (pos < src.length() && src.charAt(pos) == ':') pos++;
                Object val = readValue();
                map.put(key, val);
                skipWs();
                if (pos < src.length() && src.charAt(pos) == ',') {
                    pos++;
                } else {
                    if (pos < src.length() && src.charAt(pos) == '}') pos++;
                    break;
                }
            }
            return map;
        }

        private List<Object> readArray() {
            pos++; // '['
            List<Object> list = new ArrayList<>();
            skipWs();
            if (pos < src.length() && src.charAt(pos) == ']') {
                pos++;
                return list;
            }
            while (pos < src.length()) {
                list.add(readValue());
                skipWs();
                if (pos < src.length() && src.charAt(pos) == ',') {
                    pos++;
                } else {
                    if (pos < src.length() && src.charAt(pos) == ']') pos++;
                    break;
                }
            }
            return list;
        }

        private String readString() {
            pos++; // '"'
            StringBuilder sb = new StringBuilder();
            while (pos < src.length()) {
                char ch = src.charAt(pos++);
                if (ch == '"') break;
                if (ch == '\\' && pos < src.length()) {
                    char esc = src.charAt(pos++);
                    switch (esc) {
                        case '"', '\\', '/' -> sb.append(esc);
                        case 'b' -> sb.append('\b');
                        case 'f' -> sb.append('\f');
                        case 'n' -> sb.append('\n');
                        case 'r' -> sb.append('\r');
                        case 't' -> sb.append('\t');
                        case 'u' -> {
                            if (pos + 4 <= src.length()) {
                                sb.append((char) Integer.parseInt(src.substring(pos, pos + 4), 16));
                                pos += 4;
                            }
                        }
                        default -> sb.append(esc);
                    }
                } else {
                    sb.append(ch);
                }
            }
            return sb.toString();
        }

        private Number readNumber() {
            int start = pos;
            while (pos < src.length()) {
                char ch = src.charAt(pos);
                if ((ch >= '0' && ch <= '9') || ch == '-' || ch == '+' || ch == '.' || ch == 'e' || ch == 'E') {
                    pos++;
                } else {
                    break;
                }
            }
            String numStr = src.substring(start, pos);
            if (numStr.indexOf('.') >= 0 || numStr.indexOf('e') >= 0 || numStr.indexOf('E') >= 0) {
                return Double.parseDouble(numStr);
            }
            long v = Long.parseLong(numStr);
            if (v >= Integer.MIN_VALUE && v <= Integer.MAX_VALUE) {
                return (int) v;
            }
            return v;
        }
    }
}
