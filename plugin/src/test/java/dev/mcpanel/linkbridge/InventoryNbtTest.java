package dev.mcpanel.linkbridge;

import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.GZIPOutputStream;

/** Runs without a Minecraft server; fixtures use the pinned server's save layout. */
public final class InventoryNbtTest {
    static void check(boolean value, String message) { if(!value) throw new AssertionError(message); }
    static void spawnStaysFree() {
        check(PrivateRules.zoneTouchesSpawn(0,0,8),"No core inside the spawn");
        check(PrivateRules.zoneTouchesSpawn(127,2,8),"The basic zone may not reach the last spawn block");
        check(!PrivateRules.zoneTouchesSpawn(128,2,8),"Right next to the spawn is allowed");
        check(PrivateRules.zoneTouchesSpawn(-128,2,8) && !PrivateRules.zoneTouchesSpawn(-129,2,8),"West side");
        check(PrivateRules.zoneTouchesSpawn(3,127,8) && !PrivateRules.zoneTouchesSpawn(3,128,8),"South side");
        check(PrivateRules.zoneTouchesSpawn(3,-128,8) && !PrivateRules.zoneTouchesSpawn(3,-129,8),"North side");
        check(PrivateRules.zoneTouchesSpawn(128,2,32),"A grown zone reaches the spawn and has to be cut");
        check(!PrivateRules.zoneTouchesSpawn(300,300,32),"Far away nothing changes");
    }

    static void gameProgress() {
        var stats=GameProgress.readStats("{\"stats\":{\"minecraft:mined\":{\"minecraft:stone\":5,\"minecraft:dirt\":0}},\"DataVersion\":1}");
        check(stats.toString().equals("{\"minecraft:mined\":{\"minecraft:stone\":5}}"),"Statistics as the game wrote them");
        var adv=GameProgress.readAdvancements("{\"minecraft:story/root\":{\"criteria\":{\"b\":\"2026-12-25 10:00:00 +0000\",\"a\":\"2026-12-25 09:00:00 +0000\"},\"done\":true},"
            +"\"minecraft:recipes/misc/x\":{\"criteria\":{},\"done\":true},\"DataVersion\":1}");
        check(adv.size()==1,"Recipes and the version number are not advancements");
        var root=adv.getAsJsonObject("minecraft:story/root");
        check(root.get("done").getAsBoolean() && root.get("steps").getAsInt()==2 && root.get("at").getAsString().startsWith("2026-12-25 10"),"Steps and the last date");
    }

    static void prefixes() {
        check(new PlayerPrefixInfo("[VIP]","#ff0000",null,"none",1).tag(0).equals("<color:#ff0000><bold>[VIP]</bold></color>"),"One plain colour");
        check(new PlayerPrefixInfo("[VIP]","#ff0000","#0000ff","none",1).tag(0).equals("<gradient:#ff0000:#0000ff><bold>[VIP]</bold></gradient>"),"Gradient");
        var flow=new PlayerPrefixInfo("[VIP]","#ff0000","#0000ff","flow",1);
        check(!flow.tag(0).equals(flow.tag(1000)) && flow.tag(0).equals(flow.tag(3000)),"Flow moves and repeats");
        var pulse=new PlayerPrefixInfo("[VIP]","#ff0000","#0000ff","pulse",1);
        check(pulse.tag(0).contains("#ff0000") && pulse.tag(1500).contains("#0000ff"),"Pulse goes from one colour to the other");
        check(new PlayerPrefixInfo("<red>\\x","bad","bad","none",1).tag(0).equals("<color:#38bdf8><bold>redx</bold></color>"),"No markup from a prefix");
    }

    static void mapTimeLeft() {
        check(PrivateRules.timeLeft(57300,true).equals("15 h 55 min"),"Hours and minutes");
        check(PrivateRules.timeLeft(97200,false).equals("1 д 3 ч"),"Days and hours");
        check(PrivateRules.timeLeft(172800,true).equals("2 d"),"Whole days");
        check(PrivateRules.timeLeft(7200,true).equals("2 h"),"Whole hours");
        check(PrivateRules.timeLeft(20,false).equals("1 мин"),"The last minute");
    }

    static void deliveries() {
        int[] bag=new int[36]; java.util.Arrays.fill(bag,-1);
        check(DeliveryRules.place(1,64,i->bag[i])==null,"A full inventory makes a delivery wait");
        bag[7]=60;
        check(DeliveryRules.place(5,64,i->bag[i])==null,"A delivery is never split into what fits and what does not");
        int[] merged=DeliveryRules.place(4,64,i->bag[i]);
        check(merged[7]==4 && java.util.Arrays.stream(merged).sum()==4,"The same item is stacked without needing an empty slot");
        bag[0]=0; bag[30]=0;
        int[] spread=DeliveryRules.place(70,64,i->bag[i]);
        check(spread[7]==4 && spread[0]==64 && spread[30]==2,"The rest goes to empty slots");
        int[] tools=DeliveryRules.place(2,1,i->bag[i]);
        check(tools[0]==1 && tools[30]==1 && tools[7]==0,"Tools take one slot each");
        check(DeliveryRules.place(3,1,i->bag[i])==null,"Three tools do not fit two slots");
        for(int i=0;i<36;i++) bag[i]=64;
        check(DeliveryRules.place(1,64,i->bag[i])==null,"Full stacks take nothing more");
    }

    static void serverRules() throws IOException {
        String json;
        try(var in=LinkBridgePlugin.class.getResourceAsStream("/game-rules.json")) { json=new String(in.readAllBytes(),java.nio.charset.StandardCharsets.UTF_8); }
        var rules=ServerRules.parse(json);
        check(rules.maxStoredFuel()==FuelRules.maxStoredFuel(),"The bundled rules are in force before the panel answers");
        check(FuelRules.fuelRadius(2,4,true)==128 && FuelRules.fuelRadius(3,1,false)==32,"Radii are read as [cores][tier]");
        check(FuelRules.fuelRadius(9,0,true)==120,"Unknown tiers and extra cores are clamped");
        var wood=QuestRules.starterByKind("starter_wood");
        check(wood.target()==16 && wood.desc(true).equals("Chop 16 natural wood logs"),"Quest texts take their number from the rules");
        for(var quest:QuestRules.STARTER_QUESTS) check(!quest.desc(true).contains("{") && !quest.desc(false).contains("{"),"No placeholder is left in "+quest.kind());
        long[] bets=CasinoRules.betSteps();
        check(bets[0]==10 && bets[bets.length-1]==5000 && bets.length==9,"Bet buttons end at the server's limits");
        check(CasinoRules.betStep(99)==5000,"A menu opened under older rules cannot leave the list");
        check(ServerRules.number(12000,true).equals("12,000") && ServerRules.number(12000,false).equals("12 000"),"Prices are grouped per language");
        for(String broken:List.of("{}",json.replace("\"travel_price\": 25","\"travel_price\": 0"),json.replace("starter_wood","starter_unknown"))) {
            boolean refused=false;
            try { ServerRules.parse(broken); } catch(RuntimeException expected) { refused=true; }
            check(refused,"Unusable rules are refused");
        }
    }
    static void string(DataOutputStream out,String name,String value) throws IOException {
        out.writeByte(8); out.writeUTF(name); out.writeUTF(value);
    }
    static void item(DataOutputStream out, int slot, String name) throws IOException {
        if(slot >= 0) { out.writeByte(1); out.writeUTF("Slot"); out.writeByte(slot); }
        string(out,"id",name);
        out.writeByte(3); out.writeUTF("count"); out.writeInt(12);
        // Include a component invisible to the website's human-readable summary.
        out.writeByte(10); out.writeUTF("components");
        string(out,"minecraft:custom_data","keep me"); out.writeByte(0);
        out.writeByte(0);
    }
    static byte[] fixture() throws IOException {
        var buffer=new ByteArrayOutputStream();
        try(var out=new DataOutputStream(new GZIPOutputStream(buffer))) {
            out.writeByte(10); out.writeUTF("");
            out.writeByte(3); out.writeUTF("DataVersion"); out.writeInt(5000);
            out.writeByte(9); out.writeUTF("Inventory"); out.writeByte(10); out.writeInt(2);
            item(out,0,"minecraft:stone"); item(out,35,"minecraft:diamond");
            out.writeByte(10); out.writeUTF("equipment");
            for(String name:InventoryNbt.EQUIPMENT) { out.writeByte(10); out.writeUTF(name); item(out,-1,"minecraft:diamond"); }
            out.writeByte(0);
            out.writeByte(10); out.writeUTF("BukkitValues");
            string(out,"linkbridge:economy_task","{\"id\":\"paid-contract\",\"status\":\"done\"}");out.writeByte(0);
            string(out,"unrelated","preserve me");
            out.writeByte(7); out.writeUTF("bytes"); out.writeInt(3); out.write(new byte[]{0,1,-1});
            out.writeByte(11); out.writeUTF("ints"); out.writeInt(2); out.writeInt(42); out.writeInt(-42);
            out.writeByte(12); out.writeUTF("longs"); out.writeInt(1); out.writeLong(Long.MAX_VALUE);
            out.writeByte(0);
        }
        return buffer.toByteArray();
    }
    /** The map must show exactly the protected blocks, so every outline is compared block by block. */
    private static void zones() {
        var random=new java.util.Random(7);
        for(int round=0;round<400;round++) {
            var boxes=new java.util.ArrayList<ZoneOutline.Box>();
            for(int i=0,n=1+random.nextInt(3);i<n;i++) {
                int x=random.nextInt(24),z=random.nextInt(24),r=1+random.nextInt(8);
                boxes.add(new ZoneOutline.Box(x-r+1,z-r+1,x+r+1,z+r+1));
            }
            var cut=round%2==0?null:new ZoneOutline.Box(8,8,8+random.nextInt(9)+1,8+random.nextInt(9)+1);
            var areas=ZoneOutline.of(boxes,cut);
            for(int x=-10;x<40;x++) for(int z=-10;z<40;z++) {
                final int bx=x,bz=z;
                boolean want=boxes.stream().anyMatch(box->box.covers(bx,bz))&&(cut==null||!cut.covers(bx,bz));
                int drawn=0;
                for(var area:areas) if(around(area.outer(),x,z)&&area.holes().stream().noneMatch(hole->around(hole,bx,bz))) drawn++;
                check(drawn==(want?1:0),"Map outline matches the protected land, round "+round+" at "+x+","+z);
            }
        }
        var joined=ZoneOutline.of(List.of(new ZoneOutline.Box(0,0,256,256),new ZoneOutline.Box(14,20,270,276)),null);
        check(joined.size()==1&&joined.getFirst().outer().size()==8&&joined.getFirst().holes().isEmpty(),"Two joined cores are one zone without inner lines");
    }
    private static boolean around(List<ZoneOutline.Point> line,int x,int z) {
        boolean in=false;
        for(int i=0;i<line.size();i++) {
            var a=line.get(i); var b=line.get((i+1)%line.size());
            if((a.z()>z+0.5)!=(b.z()>z+0.5)&&x+0.5<a.x()) in=!in;
        }
        return in;
    }
    /** The guide and /menu may only offer commands that exist, in both languages alike. */
    private static void guide() throws Exception {
        String yml=new String(InventoryNbtTest.class.getResourceAsStream("/plugin.yml").readAllBytes(),java.nio.charset.StandardCharsets.UTF_8);
        var known=new java.util.HashSet<String>();
        for(String line:yml.substring(0,yml.indexOf("\npermissions:")).split("\n")) {
            if(line.matches("    [a-z]+:")) known.add(line.strip().replace(":",""));
            if(line.strip().startsWith("aliases:")) for(String alias:line.replaceAll(".*\\[|\\].*","").split(",")) known.add(alias.strip());
        }
        for(String topic:HelpMenu.topicIds()) {
            var ru=HelpMenu.lines(topic,false); var en=HelpMenu.lines(topic,true);
            check(ru.size()==en.size(),"Guide topic "+topic+" is complete in both languages");
            for(int i=0;i<ru.size();i++) {
                check(ru.get(i).startsWith("/")==en.get(i).startsWith("/"),"Guide topic "+topic+" lists the same commands");
                for(String line:List.of(ru.get(i),en.get(i))) if(line.startsWith("/")) {
                    check(line.contains(" — "),"Guide command is explained: "+line);
                    check(known.contains(line.substring(1).split(" ")[0]),"Guide command exists: "+line);
                }
            }
            check(topic.equals(HelpMenu.topicId(topic)),"Guide topic opens by its name");
        }
        for(String old:List.of("basics","travel","spawn","privates","economy","clans","chat")) check(HelpMenu.topicId(old)!=null,"Old guide topic still opens: "+old);
        check(HelpMenu.topicId("nonsense")==null,"Unknown guide topic");
        for(var item:ServerMenu.entries().entrySet()) {
            check(item.getKey()<ServerMenu.SIZE&&!ServerMenu.ROWS.containsKey(item.getKey()),"Menu slot is free: "+item.getKey());
            var entry=item.getValue();
            check(entry.ruLore().size()==entry.enLore().size(),"Menu item is complete in both languages: "+entry.en());
            if(!entry.command().isEmpty()) check(known.contains(entry.command().split(" ")[0]),"Menu command exists: "+entry.command());
        }
    }
    public static void main(String[] args) throws Exception {
        guide();
        check(new AdminConsole.GrimAlert("weloeyes","MultiActionsC",8).equals(AdminConsole.grimAlert("Grim » weloeyes нарушил MultiActionsC (x8) sprinting=true")),"Russian anti-cheat alert is read");
        check(new AdminConsole.GrimAlert(".Bed_1","Reach",3).equals(AdminConsole.grimAlert("§bGrim §8» §f.Bed_1 §bfailed §fReach* §f(x§c3§f) 3.2")),"English anti-cheat alert is read");
        check(AdminConsole.grimAlert("[GrimAC] LuckPerms detected")==null&&AdminConsole.grimAlert("Steve нарушил правила")==null,"Other lines are not alerts");
        try { check(java.nio.file.Files.readString(java.nio.file.Path.of("../mc-config/purpur/plugins/GrimAC/messages.yml")).contains("%player% &bнарушил"),"The alert wording matches GrimAC/messages.yml");
            for(String line:java.nio.file.Files.readAllLines(java.nio.file.Path.of("../mc-config/purpur/plugins/GrimAC/punishments.yml"))) if(line.contains(" kick %player% ")) check(line.contains(" kick %player% "+AdminConsole.GRIM_KICK),"Every Grim kick is recognised");
        } catch(java.io.IOException e){ throw new java.io.UncheckedIOException(e); }
        check(Hud.noticeText("§c[Рейд] Нельзя").equals("§cНельзя")&&Hud.noticeText("[Mine] Wait").equals("Wait")&&Hud.noticeText("§aHi [x]").equals("§aHi [x]"),"A notice loses its tag");
        check(Hud.fitsAboveHotbar("§c"+"a".repeat(80))&&!Hud.fitsAboveHotbar("a".repeat(81))&&!Hud.fitsAboveHotbar("a\nb"),"Long notices go to the chat");
        check(QuestRules.missingProgress(1,3,0)==1,"A core placed before its quest completes it");
        check(QuestRules.missingProgress(4,2,0)==2&&QuestRules.missingProgress(4,2,2)==0,"Earlier work is counted once");
        check(QuestRules.missingProgress(4,3,2)==1&&QuestRules.missingProgress(4,0,1)==0,"Only what is missing is added");
        zones();
        var ores=List.of(new MineOres.Mined(-1200,-20,33,1766000000000L,"minecraft:amethyst_cluster[facing=up,waterlogged=false]"),
            new MineOres.Mined(5,40,-7,1766000000001L,"minecraft:copper_ore"));
        check(ores.equals(MineOres.Mined.decode(MineOres.Mined.encode(ores))),"Mined ores survive a restart");
        check(MineOres.Mined.decode("x|y|z;"+ores.get(1).encode()).equals(List.of(ores.get(1)))&&MineOres.Mined.decode(null).isEmpty(),"A broken ore does not cost the others");
        var trip=new MineTrip(125,"world",-10.5,64,1234.25,90,-12.5f);
        check(trip.equals(MineTrip.decode(trip.encode())),"A mine trip survives a restart");
        check(MineTrip.decode(null)==null&&MineTrip.decode("soon")==null&&MineTrip.decode("a|b|c|d|e|f|g")==null,"A broken mine trip is ignored");
        var original=fixture();
        var nbt=InventoryNbt.read(original);
        check(nbt.slots().keySet().equals(Set.of(0,35,36,37,38,39,40)),"Modern equipment mapping");
        var fingerprint=InventoryNbt.fingerprint(nbt.slots().get(0));
        check(fingerprint.equals(InventoryNbt.fingerprint(nbt.itemBytes(nbt.slots().get(0)))),"Online/offline fingerprint equivalence");
        check(!nbt.delete(0,"0".repeat(64),"stale"),"Stale snapshot must not delete");
        check(nbt.slots().containsKey(0),"Stale stack preserved");
        check(!nbt.delete(0,fingerprint,"stale"),"A retried conflict cannot delete a later matching item");
        check(nbt.delete(0,fingerprint,"request-one"),"Storage deletion");
        check(!nbt.slots().containsKey(0) && nbt.slots().containsKey(35),"Only selected stack removed");
        // A replacement after an acknowledgement is lost must survive replay.
        var replacement=InventoryNbt.read(original).inventory().values().getFirst();
        nbt.inventory().values().add(replacement);
        check(nbt.delete(0,fingerprint,"request-one"),"Replay acknowledged");
        check(nbt.slots().containsKey(0),"Replay preserves replacement");
        for(int slot=36;slot<=40;slot++) {
            check(nbt.delete(slot,InventoryNbt.fingerprint(nbt.slots().get(slot)),"equipment-"+slot),"Equipment deletion");
            check(!nbt.slots().containsKey(slot),"Equipment removed");
        }
        var dir=Files.createTempDirectory("linkbridge-nbt-test");
        var file=dir.resolve("player.dat"); Files.write(file,original);
        try {
            nbt.save(file);
            var saved=InventoryNbt.read(Files.readAllBytes(file));
            check(saved.receipt().equals("equipment-40:deleted"),"Receipt survives restart");
            check(saved.root.get("unrelated").value().equals("preserve me"),"Unrelated tags preserved");
            check(Arrays.equals((byte[])saved.root.get("bytes").value(),new byte[]{0,1,-1}),"Byte array preserved");
            check(((int[])saved.root.get("ints").value())[1] == -42,"Int array preserved");
            check(((long[])saved.root.get("longs").value())[0] == Long.MAX_VALUE,"Long array preserved");
            check(Arrays.equals(Files.readAllBytes(dir.resolve("player.dat.linkbridge-backup")),original),"Backup preserves exact original");
        } finally { try(var paths=Files.list(dir)) { for(var path:paths.toList()) Files.delete(path); } Files.delete(dir); }
        var partial=InventoryNbt.read(original);
        var originalItem=partial.slots().get(0);
        var smaller=new TreeMap<>(originalItem);
        smaller.put("count",new InventoryNbt.Tag(3,7));
        partial.replaceMarketItem(0,smaller);
        check(((Number)partial.slots().get(0).get("count").value()).intValue()==7,"Partial escrow preserves remaining amount");
        check(partial.slots().get(0).get("components").equals(originalItem.get("components")),"Partial escrow preserves components");
        partial.replaceMarketItem(0,null);
        check(!partial.slots().containsKey(0),"Full escrow removes only the selected slot");
        partial.replaceMarketItem(1,smaller);
        check(partial.slots().containsKey(1) && partial.slots().containsKey(35),"Delivery keeps unrelated storage");
        partial.replaceMarketItem(39,smaller);
        check(partial.slots().containsKey(39),"Equipment replacement keeps equipment layout");
        partial.replaceMarketItem(40,null);
        check(!partial.slots().containsKey(40),"Off-hand escrow removes equipment entry");

        // Delivering an item into an empty Inventory saved with TAG_End list element type (type=0)
        // must promote the list type to TAG_Compound (type=10) instead of corrupting the .dat file.
        var emptyBuf = new ByteArrayOutputStream();
        try (var emptyOut = new DataOutputStream(new GZIPOutputStream(emptyBuf))) {
            emptyOut.writeByte(10); emptyOut.writeUTF("");
            emptyOut.writeByte(3); emptyOut.writeUTF("DataVersion"); emptyOut.writeInt(5000);
            emptyOut.writeByte(9); emptyOut.writeUTF("Inventory"); emptyOut.writeByte(0); emptyOut.writeInt(0);
            emptyOut.writeByte(0);
        }
        var emptyNbt = InventoryNbt.read(emptyBuf.toByteArray());
        emptyNbt.replaceMarketItem(0, originalItem);
        var roundTrip = InventoryNbt.read(emptyNbt.bytes());
        check(roundTrip.slots().containsKey(0), "Item delivered to empty type-0 Inventory survives round-trip");
        check(((InventoryNbt.Tags) roundTrip.root.get("Inventory").value()).type() == 10,
            "Inventory list element type promoted from 0 to 10");
        partial.marketReceipt("{\"id\":\"durable\",\"status\":\"done\",\"item_bytes\":\"saved\"}");
        var persisted=InventoryNbt.read(partial.bytes());
        check(persisted.economyReceipt().equals(nbt.economyReceipt()) && persisted.economyReceipt().contains("paid-contract"),"Economy delivery receipt survives marketplace writes and restart independently");
        check(persisted.marketReceipt().contains("saved"),"Escrow bytes persist with the player receipt for replay");
        check(persisted.root.get("unrelated").value().equals("preserve me"),"Market mutation preserves player tags");
        boolean rejected=false;
        try { InventoryNbt.read(new byte[]{1,2,3}); } catch(IOException expected) { rejected=true; }
        check(rejected,"Malformed file rejected");
        var counters=new EconomyCount();
        counters.fish=10001;counters.crops=3;counters.mined=10;counters.smelted=9;
        long[] accepted=counters.snapshot();counters.crops+=2;counters.smelted++;
        counters.subtract(accepted);
        check(Arrays.equals(counters.snapshot(),new long[]{0,0,1,2,0,1,0,0,0,0,0,0}),"Quest report acceptance preserves events arriving during the request and capped remainders");
        check(!counters.empty(),"Non-hunting progress must not be discarded as idle");
        counters.subtract(counters.snapshot());check(counters.empty(),"All objective counters drain after acceptance");
        check(QuestRules.fish("COD")&&QuestRules.fish("PUFFERFISH"),"Real fish qualify");
        check(!QuestRules.fish("BOW")&&!QuestRules.fish("LILY_PAD"),"Treasure and junk are not fish");
        check(QuestRules.harvest("WHEAT",7,7)&&QuestRules.harvest("BEETROOTS",3,3),"Mature supported crops qualify");
        check(!QuestRules.harvest("WHEAT",6,7)&&!QuestRules.harvest("WHEAT",0,7)&&!QuestRules.harvest("COCOA",2,2),"Young replanted and unsupported crops cannot farm progress");
        check(QuestRules.harvestFruit("MELON")&&QuestRules.harvestFruit("PUMPKIN"),"Melons and pumpkins qualify as harvested fruits");
        check(!QuestRules.harvestFruit("CARVED_PUMPKIN")&&!QuestRules.harvestFruit("MELON_STEM")&&!QuestRules.harvestFruit("PUMPKIN_STEM"),"Carved pumpkins and stems do not count as harvested fruits");
        check(QuestRules.STARTER_QUESTS.size()==36,"Starter journey defines 36 quests");
        serverRules();
        deliveries();
        spawnStaysFree();
        mapTimeLeft();
        gameProgress();
        prefixes();
        check(QuestRules.starterByStage(1).kind().equals("starter_wood"),"Starter stage 1 is starter_wood");
        check(QuestRules.starterByStage(18).kind().equals("starter_36"),"Starter stage 18 is starter_36");
        check(QuestRules.starterByStage(36).kind().equals("starter_35"),"Starter stage 36 is starter_35");
        check(QuestRules.isDailyKind("lumberjack")&&QuestRules.isDailyKind("smelting")&&QuestRules.isDailyKind("ranching"),"New daily kinds qualify");
        check(QuestRules.smeltable("IRON_INGOT")&&QuestRules.cookedFood("COOKED_BEEF"),"Smelting and cooked food rules classify correctly");
        check(QuestRules.ironArmor("IRON_CHESTPLATE")&&QuestRules.diamondTool("DIAMOND_PICKAXE"),"Iron armor and diamond tool rules classify correctly");
        check(QuestRules.isArtificialSpawnReason("SPAWNER")&&QuestRules.isArtificialSpawnReason("SPAWNER_EGG")&&QuestRules.isArtificialSpawnReason("TRIAL_SPAWNER"),"Artificial spawn reasons are blocked");
        check(!QuestRules.isArtificialSpawnReason("NATURAL")&&!QuestRules.isArtificialSpawnReason("JOCKEY")&&!QuestRules.isArtificialSpawnReason("PATROL")&&!QuestRules.isArtificialSpawnReason("NETHER_PORTAL"),"Natural spawn reasons are allowed");
        check(QuestRules.computeCraftedAmount(false,"LEFT","PICKUP_ALL",4,64,true,false,0,true,0,0)==4,"Normal click on empty cursor crafts one recipe output");
        check(QuestRules.computeCraftedAmount(false,"LEFT","PICKUP_ALL",4,64,false,true,61,true,0,0)==0,"Normal click with nearly full cursor does not fake craft progress");
        check(QuestRules.computeCraftedAmount(false,"NUMBER_KEY","HOTBAR_SWAP",1,1,true,false,0,false,0,0)==0,"Hotbar swap into occupied slot does not craft");
        check(QuestRules.computeCraftedAmount(true,"SHIFT_LEFT","MOVE_TO_OTHER_INVENTORY",4,64,true,false,0,true,20,128)==80,"Shift-click crafting counts more than 64 items when space allows");
        check(QuestRules.computeCraftedAmount(true,"SHIFT_LEFT","MOVE_TO_OTHER_INVENTORY",4,64,true,false,0,true,10,14)==12,"Shift-click crafting rounds down to whole recipe outputs");

        // In-game /sell command price and lot calculations
        check(SellRules.parseUnitPrice("10") == 10L, "Valid unit price parses");
        check(SellRules.parseUnitPrice("1000000000") == 1000000000L, "Maximum 1B unit price parses");
        boolean unitZeroFailed = false;
        try { SellRules.parseUnitPrice("0"); } catch (IllegalArgumentException e) { unitZeroFailed = true; }
        check(unitZeroFailed, "Unit price of 0 is rejected");
        boolean unitNegativeFailed = false;
        try { SellRules.parseUnitPrice("-5"); } catch (IllegalArgumentException e) { unitNegativeFailed = true; }
        check(unitNegativeFailed, "Negative unit price is rejected");
        boolean unitOverflowFailed = false;
        try { SellRules.parseUnitPrice("1000000001"); } catch (IllegalArgumentException e) { unitOverflowFailed = true; }
        check(unitOverflowFailed, "Unit price over 1B is rejected");

        // Lot price: default calculation (unit * quantity)
        check(SellRules.parseLotPrice(null, 10L, 64) == 640L, "Default lot price computes unit * quantity");
        check(SellRules.parseLotPrice(null, 500L, 1) == 500L, "Single-item default lot price equals unit price");
        // Lot price: explicit override
        check(SellRules.parseLotPrice("500", 10L, 64) == 500L, "Explicit lot price override is preserved");
        boolean lotOverLimitFailed = false;
        try { SellRules.parseLotPrice("1000000001", 10L, 64); } catch (IllegalArgumentException e) { lotOverLimitFailed = true; }
        check(lotOverLimitFailed, "Explicit lot price over 1B is rejected");
        boolean lotOverflowFailed = false;
        try { SellRules.parseLotPrice(null, 50000000L, 30); } catch (ArithmeticException e) { lotOverflowFailed = true; }
        check(lotOverflowFailed, "Default lot price overflowing 1B is rejected");

        // Item display name formatting
        check(SellRules.formatItemName("Custom Sword", "DIAMOND_SWORD").equals("Custom Sword"), "Custom display name preserved");
        check(SellRules.formatItemName(null, "DIAMOND_SWORD").equals("Diamond Sword"), "Material name formatted cleanly");
        check(SellRules.formatItemName(null, "OAK_PLANKS").equals("Oak Planks"), "Multi-word material name formatted cleanly");

        // In-game /market GUI and purchase rules
        check(MarketRules.parsePage(null) == 1, "Null page defaults to 1");
        check(MarketRules.parsePage("") == 1, "Blank page defaults to 1");
        check(MarketRules.parsePage("0") == 1, "Page 0 clamped to 1");
        check(MarketRules.parsePage("-5") == 1, "Negative page clamped to 1");
        check(MarketRules.parsePage("abc") == 1, "Malformed page defaults to 1");
        check(MarketRules.parsePage("4") == 4, "Valid page parses");

        // Purchase quantity computation
        check(MarketRules.computePurchaseQuantity(false, 10L, 150L, 16) == 1, "Unit purchase buys 1");
        check(MarketRules.computePurchaseQuantity(true, 10L, 150L, 16) == 16, "Lot purchase buys all remaining");
        check(MarketRules.computePurchaseQuantity(false, null, 150L, 16) == 16, "Lot-only listing buys all remaining");

        // Purchase total computation
        check(MarketRules.computePurchaseTotal(false, 10L, 150L, 2, 16) == 20L, "Unit total = unit_price * quantity");
        check(MarketRules.computePurchaseTotal(true, 10L, 150L, 16, 16) == 150L, "Lot total = lot_price");

        // Title formatting
        check(MarketRules.formatInventoryTitle(1, 3, "").equals("Marketplace (Page 1/3)"), "Default title formatted cleanly");
        check(MarketRules.formatInventoryTitle(2, 5, "diamond").equals("Market (diamond) P.2/5"), "Filter title formatted cleanly");

        // Equipment repair rules and tier pricing
        // 1. Iron equipment (tools, weapons, armor)
        check(RepairRules.isIronEquipment("IRON_SWORD"), "Iron sword qualifies");
        check(RepairRules.isIronEquipment("IRON_PICKAXE"), "Iron pickaxe qualifies");
        check(RepairRules.isIronEquipment("IRON_CHESTPLATE"), "Iron chestplate qualifies");
        check(RepairRules.isRepairableMaterial("IRON_HELMET"), "Iron helmet is repairable");
        check(RepairRules.unitPrice("IRON_SWORD") == 35L, "Iron repair price is 35 coins");

        // 2. Golden armor
        check(RepairRules.isGoldenArmor("GOLDEN_HELMET"), "Golden helmet qualifies");
        check(RepairRules.isGoldenArmor("GOLDEN_CHESTPLATE"), "Golden chestplate qualifies");
        check(RepairRules.isGoldenArmor("GOLDEN_LEGGINGS"), "Golden leggings qualifies");
        check(RepairRules.isGoldenArmor("GOLDEN_BOOTS"), "Golden boots qualifies");
        check(!RepairRules.isGoldenArmor("GOLDEN_SWORD"), "Golden sword is not armor");
        check(!RepairRules.isGoldenArmor("GOLDEN_PICKAXE"), "Golden pickaxe is not armor");
        check(RepairRules.isRepairableMaterial("GOLDEN_CHESTPLATE"), "Golden chestplate is repairable");
        check(!RepairRules.isRepairableMaterial("GOLDEN_AXE"), "Golden axe is not repairable");
        check(RepairRules.unitPrice("GOLDEN_CHESTPLATE") == 50L, "Golden armor repair price is 50 coins");

        // 3. Diamond armor
        check(RepairRules.isDiamondArmor("DIAMOND_HELMET"), "Diamond helmet qualifies");
        check(RepairRules.isDiamondArmor("DIAMOND_CHESTPLATE"), "Diamond chestplate qualifies");
        check(RepairRules.isDiamondArmor("DIAMOND_LEGGINGS"), "Diamond leggings qualifies");
        check(RepairRules.isDiamondArmor("DIAMOND_BOOTS"), "Diamond boots qualifies");
        check(!RepairRules.isDiamondArmor("DIAMOND_SWORD"), "Diamond sword is not armor");
        check(!RepairRules.isDiamondArmor("DIAMOND_SHOVEL"), "Diamond shovel is not armor");
        check(RepairRules.isRepairableMaterial("DIAMOND_BOOTS"), "Diamond boots is repairable");
        check(!RepairRules.isRepairableMaterial("DIAMOND_HOE"), "Diamond hoe is not repairable");
        check(RepairRules.unitPrice("DIAMOND_LEGGINGS") == 200L, "Diamond armor repair price is 200 coins");

        // 4. Netherite armor
        check(RepairRules.isNetheriteArmor("NETHERITE_HELMET"), "Netherite helmet qualifies");
        check(RepairRules.isNetheriteArmor("NETHERITE_CHESTPLATE"), "Netherite chestplate qualifies");
        check(RepairRules.isNetheriteArmor("NETHERITE_LEGGINGS"), "Netherite leggings qualifies");
        check(RepairRules.isNetheriteArmor("NETHERITE_BOOTS"), "Netherite boots qualifies");
        check(!RepairRules.isNetheriteArmor("NETHERITE_SWORD"), "Netherite sword is not armor");
        check(!RepairRules.isNetheriteArmor("NETHERITE_PICKAXE"), "Netherite pickaxe is not armor");
        check(RepairRules.isRepairableMaterial("NETHERITE_HELMET"), "Netherite helmet is repairable");
        check(!RepairRules.isRepairableMaterial("NETHERITE_SWORD"), "Netherite sword is not repairable");
        check(RepairRules.unitPrice("NETHERITE_HELMET") == 600L, "Netherite armor repair price is 600 coins");

        // 5. Other unrepairable materials
        check(!RepairRules.isRepairableMaterial("LEATHER_CHESTPLATE"), "Leather chestplate is not repairable");
        check(!RepairRules.isRepairableMaterial("CHAINMAIL_HELMET"), "Chainmail is not repairable");
        check(!RepairRules.isRepairableMaterial("BOW"), "Bow is not repairable");
        check(!RepairRules.isRepairableMaterial("DIRT"), "Dirt is not repairable");
        check(RepairRules.unitPrice("LEATHER_CHESTPLATE") == null, "Unrepairable item has null unit price");

        // Private block rules
        check(PrivateRules.nextBlockPrice(0) == 400L, "1st private block price is 400");
        check(PrivateRules.nextBlockPrice(1) == 12000L, "2nd private block price is 12000");
        check(PrivateRules.nextBlockPrice(2) == 30000L, "3rd private block price is 30000");
        check(PrivateRules.requiredReserve(1) == 0L, "1st private block has no reserve requirement");
        check(PrivateRules.requiredReserve(2) == 1000L, "2nd private block requires 1000 reserve");
        check(PrivateRules.requiredReserve(3) == 1000L, "3rd private block requires 1000 reserve");
        check(PrivateRules.nextBlockPrice(3) == -1L, "4th private block is rejected");
        check(PrivateRules.radiusToSize(16) == 32, "Radius 16 is size 32x32 (2x2 chunks)");
        check(PrivateRules.radiusToSize(40) == 80, "Radius 40 is size 80x80 (5x5 chunks)");
        check(PrivateRules.radiusToSize(80) == 160, "Radius 80 is size 160x160 (10x10 chunks)");
        check(PrivateRules.radiusToSize(240) == 480, "Radius 240 is size 480x480 (30x30 chunks)");
        check(PrivateRules.radiusToChunks(8) == 1, "Radius 8 is 1x1 chunks");
        check(PrivateRules.radiusToChunks(16) == 2, "Radius 16 is 2x2 chunks");
        check(PrivateRules.radiusToChunks(40) == 5, "Radius 40 is 5x5 chunks");
        check(PrivateRules.radiusToChunks(48) == 6, "Radius 48 is 6x6 chunks");
        check(PrivateRules.radiusToChunks(80) == 10, "Radius 80 is 10x10 chunks");
        check(PrivateRules.radiusToChunks(128) == 16, "Radius 128 is 16x16 chunks");
        check(PrivateRules.radiusToChunks(240) == 30, "Radius 240 is 30x30 chunks");
        check(PrivateRules.sizeToRadius(256) == 128, "Size 256 has radius 128");
        check(PrivateRules.isInside(228, 328, 100, 200, 128), "Coordinate inside 256x256 boundary");
        check(!PrivateRules.isInside(229, 200, 100, 200, 128), "Coordinate outside 256x256 boundary");
        var owner = UUID.randomUUID();
        var member = UUID.randomUUID();
        var stranger = UUID.randomUUID();
        check(PrivateRules.canAccess(owner, owner, List.of(member)), "Owner can access");
        check(PrivateRules.canAccess(member, owner, List.of(member)), "Member can access");
        check(!PrivateRules.canAccess(stranger, owner, List.of(member)), "Stranger cannot access");

        // Fuel rules
        check(FuelRules.fuelDuration(1) == 7200L, "Tier 1 fuel gives 2 hours");
        check(FuelRules.fuelDuration(4) == 21600L, "Tier 4 fuel gives 6 hours");
        check(FuelRules.fuelRadius(1) == 8, "Tier 1 fuel gives radius 8 (1x1 chunks / 16x16)");
        check(FuelRules.fuelRadius(4) == 48, "Tier 4 fuel gives radius 48 (6x6 chunks / 96x96)");
        check(FuelRules.fuelRadius(1, 1) == 8, "1 core Tier 1 = 1 chunk");
        check(FuelRules.fuelRadius(1, 2) == 16, "1 core Tier 2 = 2 chunks");
        check(FuelRules.fuelRadius(1, 3) == 32, "1 core Tier 3 = 4 chunks");
        check(FuelRules.fuelRadius(1, 4) == 48, "1 core Tier 4 = 6 chunks");
        check(FuelRules.fuelRadius(2, 1) == 40, "2 cores Tier 1 = 5 chunks");
        check(FuelRules.fuelRadius(2, 2) == 64, "2 cores Tier 2 = 8 chunks");
        check(FuelRules.fuelRadius(2, 3) == 96, "2 cores Tier 3 = 12 chunks");
        check(FuelRules.fuelRadius(2, 4) == 128, "2 cores Tier 4 = 16 chunks");
        check(FuelRules.fuelRadius(3, 1) == 120, "3 cores Tier 1 = 15 chunks");
        check(FuelRules.fuelRadius(3, 2) == 160, "3 cores Tier 2 = 20 chunks");
        check(FuelRules.fuelRadius(3, 3) == 200, "3 cores Tier 3 = 25 chunks");
        check(FuelRules.fuelRadius(3, 4) == 240, "3 cores Tier 4 = 30 chunks");
        check(FuelRules.isInsideRenderedMap("world", 0, 0), "Overworld origin is inside rendered map");
        check(FuelRules.isInsideRenderedMap("world", 1000, -1000), "Overworld ±1000 boundary is inside rendered map");
        check(!FuelRules.isInsideRenderedMap("world", 1001, 0), "Overworld >1000 is outside rendered map");
        check(!FuelRules.isInsideRenderedMap("world_nether", 0, 0), "Nether is outside rendered map");
        check(FuelRules.fuelRadius(1, 1, false) == 8, "Outside map: 1 core Tier 1 = 1x1 chunk");
        check(FuelRules.fuelRadius(1, 2, false) == 16, "Outside map: 1 core Tier 2 = 2x2 chunks");
        check(FuelRules.fuelRadius(1, 3, false) == 24, "Outside map: 1 core Tier 3 = 3x3 chunks");
        check(FuelRules.fuelRadius(1, 4, false) == 40, "Outside map: 1 core Tier 4 = 5x5 chunks");
        check(FuelRules.fuelRadius(2, 4, false) == 56, "Outside map: 2 cores Tier 4 = 7x7 chunks");
        check(FuelRules.fuelRadius(3, 4, false) == 80, "Outside map: 3 cores Tier 4 = 10x10 chunks");
        check(FuelRules.calculateNewTier(1, 4) == 4, "Higher crystal tier upgrades zone tier");
        check(FuelRules.calculateNewTier(4, 2) == 4, "Lower crystal tier retains existing higher tier");
        check(FuelRules.calculateNewFuel(1000L, 1) == 8200L, "Fuel addition accumulates duration");
        check(FuelRules.calculateNewFuel(FuelRules.maxStoredFuel() - 100L, 4) == FuelRules.maxStoredFuel(), "Fuel accumulation caps at 72 hours");
        check(FuelRules.oreTier("COPPER_ORE") == 1, "Copper is Tier 1");
        check(FuelRules.oreTier("DEEPSLATE_LAPIS_ORE") == 2, "Lapis is Tier 2");
        check(FuelRules.oreTier("REDSTONE_ORE") == 3, "Redstone is Tier 3");
        check(FuelRules.oreTier("DEEPSLATE_EMERALD_ORE") == 4, "Emerald is Tier 4");
        check(FuelRules.oreTier("STONE") == 0, "Stone is Tier 0");
        check(FuelRules.isNonFuelOre("COAL_ORE"), "Coal ore is non-fuel");
        check(FuelRules.isNonFuelOre("DEEPSLATE_IRON_ORE"), "Deepslate iron ore is non-fuel");
        check(FuelRules.isNonFuelOre("GOLD_ORE"), "Gold ore is non-fuel");
        check(FuelRules.isNonFuelOre("DIAMOND_ORE"), "Diamond ore is non-fuel");
        check(!FuelRules.isNonFuelOre("COPPER_ORE"), "Copper ore is fuel");
        check(!FuelRules.isNonFuelOre("LAPIS_ORE"), "Lapis ore is fuel");
        check(!FuelRules.isNonFuelOre("REDSTONE_ORE"), "Redstone ore is fuel");
        check(!FuelRules.isNonFuelOre("EMERALD_ORE"), "Emerald ore is fuel");
        check(!FuelRules.isNonFuelOre("STONE"), "Stone is not an ore");

        // PlacedPrivateBlock fuel queue & withdrawal rules
        var pbTest = new PlacedPrivateBlock(
            "test-id", owner, "OwnerUser", 1, "world", 100, 64, 200, true,
            16, 0L, 1, 7200L, 10800L, 0L, 21600L, List.of()
        );
        check(pbTest.tier1Seconds == 7200L, "Tier 1 seconds initialized");
        check(pbTest.tier2Seconds == 10800L, "Tier 2 seconds initialized");
        check(pbTest.tier3Seconds == 0L, "Tier 3 seconds initialized to 0");
        check(pbTest.tier4Seconds == 21600L, "Tier 4 seconds initialized");
        check(pbTest.totalFuelSeconds() == 39600L, "Total fuel is sum of all tier seconds");
        check(pbTest.activeTier() == 4, "Active tier is highest tier with time > 0 (Tier 4)");
        check(pbTest.radius == 48, "Active radius is 1-core Tier 4 radius (48)");

        // Withdrawal test
        check(pbTest.withdrawFuel(1, 1), "Can withdraw 1 Tier 1 crystal (7200s)");
        check(pbTest.tier1Seconds == 0L, "Tier 1 seconds is now 0");
        check(!pbTest.withdrawFuel(1, 1), "Cannot withdraw when not enough fuel in tier");
        check(pbTest.totalFuelSeconds() == 32400L, "Total fuel updated after withdrawal");

        // Transition test: tick down Tier 4 until 0
        pbTest.tier4Seconds = 1L;
        pbTest.tickSecond();
        check(pbTest.tier4Seconds == 0L, "Tier 4 seconds reached 0");
        check(pbTest.activeTier() == 2, "Active tier transitioned to Tier 2 (since Tier 3 and 1 are 0)");
        check(pbTest.radius == 16, "Radius updated to 1-core Tier 2 radius (16)");
        pbTest.clusterCoreCount = 3;
        pbTest.updateComputedRadius();
        check(pbTest.radius == 160, "Radius updated to 3-core Tier 2 radius (160 / 20x20 chunks)");
        pbTest.addFuel(4, 3600L);
        check(pbTest.radius == 240, "3-core Tier 4 reaches 30x30 chunks (radius 240)");

        // Prospector pickaxe rules
        check(PickaxeRules.pickaxePrice(1) == 200L, "Tier 1 pickaxe price is 200");
        check(PickaxeRules.pickaxePrice(2) == 1800L, "Tier 2 pickaxe price is 1800");
        check(PickaxeRules.pickaxePrice(3) == 9500L, "Tier 3 pickaxe price is 9500");
        check(PickaxeRules.pickaxePrice(4) == 24000L, "Tier 4 pickaxe price is 24000");
        check(PickaxeRules.requiredReserve(1) == 0L, "Tier 1 pickaxe has no reserve requirement");
        check(PickaxeRules.requiredReserve(2) == 1000L, "Tier 2 pickaxe requires 1000 reserve");
        check(PickaxeRules.requiredReserve(4) == 1000L, "Tier 4 pickaxe requires 1000 reserve");
        check(PickaxeRules.canMineTier(1, 1), "Tier 1 pickaxe can mine Tier 1 ore");
        check(!PickaxeRules.canMineTier(1, 2), "Tier 1 pickaxe cannot mine Tier 2 ore");
        check(PickaxeRules.canMineTier(3, 2), "Tier 3 pickaxe can mine Tier 2 ore");
        check(PickaxeRules.canMineTier(4, 4), "Tier 4 pickaxe can mine Tier 4 ore");
        check(PickaxeRules.canUseInWorld(0, "world"), "Regular pickaxe works in overworld");
        check(PickaxeRules.canUseInWorld(4, "mine_world"), "Tier 4 prospector pickaxe works in mine_world");
        check(!PickaxeRules.canUseInWorld(4, "world")
            && !PickaxeRules.canUseInWorld(1, "world_nether")
            && !PickaxeRules.canUseInWorld(3, "world_the_end"),
            "Prospector pickaxes are blocked outside mine_world");

        // Expedition rules
        long now = 1000000L;
        check(ExpeditionRules.canEnter(0L, now), "First entry is allowed");
        check(ExpeditionRules.canEnter(now - 14400L, now), "Entry allowed after 4 hours");
        check(!ExpeditionRules.canEnter(now - 3600L, now), "Entry rejected during 4-hour cooldown");
        check(ExpeditionRules.remainingCooldown(now - 3600L, now) == 10800L, "Remaining cooldown computes correctly");
        check(ExpeditionRules.formatDuration(300L).equals("05:00"), "5 minutes formats as 05:00");
        check(ExpeditionRules.formatDuration(45L).equals("00:45"), "45 seconds formats as 00:45");

        // Scoreboard formatting rules
        check(ScoreboardRules.formatCoins(0L).equals("0"), "Zero coins formats cleanly");
        check(ScoreboardRules.formatCoins(12450L).equals("12 450"), "Thousands separate with spaces");
        check(ScoreboardRules.formatCooldown(0L).equals("Готово"), "Zero cooldown shows Готово");
        check(ScoreboardRules.formatCooldown(25L).equals("25s"), "Sub-minute cooldown shows seconds");
        check(ScoreboardRules.formatCooldown(125L).equals("2m 05s"), "Multi-minute cooldown formats mm ss");

        // Raid rules
        check(RaidRules.BREACH_DURATION_SECONDS == 300L, "Breach lasts 5 minutes");
        check(RaidRules.BREACH_RADIUS == 3, "Breach radius is 3 blocks");
        check(RaidRules.FUSE_SECONDS == 10, "Fuse is 10 seconds");
        check(RaidRules.chargePrice() == 10000L, "Breach charge costs 10000 coins");
        check(RaidRules.tntPrice() == 4000L, "Raid TNT costs 4000 coins");

        // Raid interactable and TNT damage permissions
        // In raid: only chests/barrels/shulkers can be opened, NOT doors or trapdoors
        check(PrivateRules.canOpenInRaid("CHEST"), "Chest can be opened in raid");
        check(PrivateRules.canOpenInRaid("TRAPPED_CHEST"), "Trapped chest can be opened in raid");
        check(PrivateRules.canOpenInRaid("BARREL"), "Barrel can be opened in raid");
        check(PrivateRules.canOpenInRaid("PURPLE_SHULKER_BOX"), "Shulker box can be opened in raid");
        check(!PrivateRules.canOpenInRaid("OAK_DOOR"), "Doors CANNOT be opened in raid");
        check(!PrivateRules.canOpenInRaid("IRON_DOOR"), "Iron doors CANNOT be opened in raid");
        check(!PrivateRules.canOpenInRaid("OAK_TRAPDOOR"), "Trapdoors CANNOT be opened in raid");
        check(!PrivateRules.canOpenInRaid("LEVER"), "Levers CANNOT be opened in raid");
        check(!PrivateRules.canOpenInRaid("STONE_BUTTON"), "Buttons CANNOT be opened in raid");

        // Doors and switches classification
        check(PrivateRules.isDoorOrSwitch("OAK_DOOR"), "Oak door is door");
        check(PrivateRules.isDoorOrSwitch("OAK_TRAPDOOR"), "Trapdoor is door/switch");
        check(PrivateRules.isDoorOrSwitch("OAK_FENCE_GATE"), "Fence gate is door/switch");
        check(PrivateRules.isDoorOrSwitch("LEVER"), "Lever is switch");
        check(PrivateRules.isDoorOrSwitch("STONE_BUTTON"), "Button is switch");
        check(!PrivateRules.isDoorOrSwitch("CHEST"), "Chest is not a door/switch");

        // TNT base breaching vs container looting & plain TNT isolation
        // 1. Plain TNT never damages private zones (even during raids or for members)
        check(!PrivateRules.canTntDamageBlock("OAK_DOOR", false, false, false), "Plain TNT cannot damage base");
        check(!PrivateRules.canTntDamageBlock("OAK_DOOR", false, false, true), "Plain TNT cannot damage base even in raid");
        check(!PrivateRules.canTntDamageBlock("CHEST", true, false, false), "Plain TNT cannot damage private zone even for members");
        check(!PrivateRules.canTntDamageBlock("OAK_DOOR", false, true, false), "Raid TNT cannot damage base without active raid");

        // 2. Raid TNT during active raid breaks walls, doors, containers & high-blast blocks, but protects bedrock/cores
        check(PrivateRules.canTntDamageBlock("OAK_DOOR", false, true, true), "Raid TNT destroys doors in active raid");
        check(PrivateRules.canTntDamageBlock("OAK_TRAPDOOR", false, true, true), "Raid TNT destroys trapdoors in active raid");
        check(PrivateRules.canTntDamageBlock("OAK_PLANKS", false, true, true), "Raid TNT destroys walls/planks in active raid");
        check(PrivateRules.canTntDamageBlock("COBBLESTONE", false, true, true), "Raid TNT destroys stone in active raid");
        check(PrivateRules.canTntDamageBlock("GLASS", false, true, true), "Raid TNT destroys windows in active raid");
        check(PrivateRules.canTntDamageBlock("CHEST", false, true, true), "Raid TNT explodes chests in active raid");
        check(PrivateRules.canTntDamageBlock("BARREL", false, true, true), "Raid TNT explodes barrels in active raid");
        check(PrivateRules.canTntDamageBlock("SHULKER_BOX", false, true, true), "Raid TNT explodes shulkers in active raid");
        check(PrivateRules.canTntDamageBlock("OBSIDIAN", false, true, true), "Raid TNT explodes obsidian in active raid");
        check(PrivateRules.canTntDamageBlock("CRYING_OBSIDIAN", false, true, true), "Raid TNT explodes crying obsidian in active raid");
        check(!PrivateRules.canTntDamageBlock("LODESTONE", false, true, true), "Raid TNT must NOT destroy private core lodestone");
        check(!PrivateRules.canTntDamageBlock("BEDROCK", false, true, true), "Raid TNT must NOT destroy bedrock");

        // Private zone creeper and explosion defense rules
        var ownerUuid = UUID.randomUUID();
        var memberUuid = UUID.randomUUID();
        var strangerUuid = UUID.randomUUID();
        var zoneMembers = List.of(memberUuid);

        check(PrivateRules.canExplosionDamageZone(ownerUuid, ownerUuid, zoneMembers),
            "Owner triggering creeper in own base allows damage (vanilla consequences)");
        check(PrivateRules.canExplosionDamageZone(memberUuid, ownerUuid, zoneMembers),
            "Member triggering creeper in base allows damage");
        check(!PrivateRules.canExplosionDamageZone(strangerUuid, ownerUuid, zoneMembers),
            "Stranger triggering creeper must NOT damage private zone blocks");
        check(!PrivateRules.canExplosionDamageZone(null, ownerUuid, zoneMembers),
            "Unidentified / untargeted creeper explosion must NOT damage private zone blocks");

        // PvP Combat Mode rules
        check(PvpCombatRules.isBlockedCommand("/home"), "PvP blocks /home");
        check(PvpCombatRules.isBlockedCommand("/home 2"), "PvP blocks /home 2");
        check(PvpCombatRules.isBlockedCommand("/linkbridge:ps tp 1"), "PvP blocks namespaced /ps");
        check(PvpCombatRules.isBlockedCommand("/CLAN HOME"), "PvP blocks /clan home (case-insensitive)");
        check(PvpCombatRules.isBlockedCommand("/services travel"), "PvP blocks /services travel");
        check(PvpCombatRules.isBlockedCommand("/market"), "PvP blocks /market");
        check(PvpCombatRules.isBlockedCommand("/sell 100"), "PvP blocks /sell");
        check(PvpCombatRules.isBlockedCommand("/bank deposit 50"), "PvP blocks /bank");
        check(PvpCombatRules.isBlockedCommand("/mine"), "PvP blocks /mine");
        check(PvpCombatRules.isBlockedCommand("/mail"), "PvP blocks /mail");
        check(PvpCombatRules.isBlockedCommand("/enderchest"), "PvP blocks /enderchest");
        check(PvpCombatRules.isBlockedCommand("/logout"), "PvP blocks /logout");
        check(!PvpCombatRules.isBlockedCommand("/bal"), "PvP allows /bal");
        check(!PvpCombatRules.isBlockedCommand("/clan info"), "PvP allows /clan info");
        check(!PvpCombatRules.isBlockedCommand("/report player Griefer"), "PvP allows /report");
        check(!PvpCombatRules.isBlockedCommand("/quests"), "PvP allows /quests");

        long expiresAt = 100_000L;
        check(PvpCombatRules.remainingMillis(expiresAt, 75_500L) == 24_500L, "PvP remaining millis exact");
        check(PvpCombatRules.remainingMillis(expiresAt, 105_000L) == 0L, "PvP remaining millis clamped to 0");
        check(PvpCombatRules.remainingSecondsCeil(expiresAt, 70_001L) == 30L, "PvP ceiling seconds rounds up");
        check(PvpCombatRules.remainingSecondsCeil(expiresAt, 100_000L) == 0L, "PvP 0 seconds at expiry");
        check(Math.abs(PvpCombatRules.progressFraction(expiresAt, 85_000L, 30_000L) - 0.5f) < 0.0001f,
            "PvP progress bar halfway");

        // Breach auto-restoration ordering and multi-block / floor-support rules
        check(BreachRestoreRules.restorePassPriority("OAK_PLANKS", true) == 0,
            "Solid floor planks restore in pass 0");
        check(BreachRestoreRules.restorePassPriority("COBBLESTONE", true) == 0,
            "Solid cobblestone walls restore in pass 0");
        check(BreachRestoreRules.restorePassPriority("OAK_DOOR", true) == 1,
            "Doors restore in pass 1 after floor blocks");
        check(BreachRestoreRules.restorePassPriority("YELLOW_BED", true) == 1,
            "Beds restore in pass 1 after floor blocks");
        check(BreachRestoreRules.restorePassPriority("TORCH", false) == 1,
            "Torches restore in pass 1 after walls/floors");
        check(BreachRestoreRules.restorePassPriority("LADDER", false) == 1,
            "Ladders restore in pass 1 after walls");

        check(BreachRestoreRules.isSupportedAboveCandidate("OAK_DOOR", true),
            "Door standing on blown-up floor is snapshotted");
        check(BreachRestoreRules.isSupportedAboveCandidate("YELLOW_BED", true),
            "Bed resting on blown-up floor is snapshotted");
        check(BreachRestoreRules.isSupportedAboveCandidate("WHITE_CARPET", false),
            "Carpet on floor is snapshotted");
        check(!BreachRestoreRules.isSupportedAboveCandidate("OAK_PLANKS", true),
            "Regular solid wall above floor is not treated as attachable");

        int[] doorUp = BreachRestoreRules.partnerOffset("BOTTOM", null);
        check(doorUp[0] == 0 && doorUp[1] == 1 && doorUp[2] == 0, "Bottom door partner is UP");
        int[] doorDown = BreachRestoreRules.partnerOffset("TOP", null);
        check(doorDown[0] == 0 && doorDown[1] == -1 && doorDown[2] == 0, "Top door partner is DOWN");
        int[] bedHead = BreachRestoreRules.partnerOffset("FOOT", "EAST");
        check(bedHead[0] == 1 && bedHead[1] == 0 && bedHead[2] == 0, "Bed FOOT facing EAST finds HEAD at +X");
        int[] bedFoot = BreachRestoreRules.partnerOffset("HEAD", "NORTH");
        check(bedFoot[0] == 0 && bedFoot[1] == 0 && bedFoot[2] == 1, "Bed HEAD facing NORTH finds FOOT at +Z");

        // Updated raid protection rules: doors/switches open anytime, containers only during raid
        check(PrivateRules.canStrangerInteract("OAK_DOOR", false),
            "Doors are openable in private zones without raid");
        check(PrivateRules.canStrangerInteract("OAK_TRAPDOOR", false),
            "Trapdoors are openable in private zones without raid");
        check(PrivateRules.canStrangerInteract("OAK_FENCE_GATE", false),
            "Fence gates are openable in private zones without raid");
        check(PrivateRules.canStrangerInteract("STONE_BUTTON", false),
            "Buttons are usable in private zones without raid");
        check(PrivateRules.canStrangerInteract("LEVER", false),
            "Levers are usable in private zones without raid");
        check(PrivateRules.canStrangerInteract("OAK_DOOR", true),
            "Doors remain openable during active raid");

        check(!PrivateRules.canStrangerInteract("CHEST", false),
            "Chests are locked outside active raid");
        check(!PrivateRules.canStrangerInteract("BARREL", false),
            "Barrels are locked outside active raid");
        check(!PrivateRules.canStrangerInteract("SHULKER_BOX", false),
            "Shulker boxes are locked outside active raid");
        check(!PrivateRules.canStrangerInteract("FURNACE", false),
            "Furnaces are locked outside active raid");
        check(PrivateRules.canStrangerInteract("CHEST", true),
            "Chests unlock during active raid");
        check(PrivateRules.canStrangerInteract("BARREL", true),
            "Barrels unlock during active raid");
        check(PrivateRules.canStrangerInteract("PURPLE_SHULKER_BOX", true),
            "Shulker boxes unlock during active raid");

        // Raid TNT placement restriction
        check(!PrivateRules.canPlaceRaidTnt(false, false, false),
            "Raid TNT cannot be placed in wilderness");
        check(!PrivateRules.canPlaceRaidTnt(true, true, false),
            "Raid TNT cannot be placed in own/ally private zone");
        check(!PrivateRules.canPlaceRaidTnt(true, true, true),
            "Raid TNT cannot be placed in own/ally zone even if breached");
        check(!PrivateRules.canPlaceRaidTnt(true, false, false),
            "Raid TNT cannot be placed in enemy private zone before breach charge starts raid");
        check(PrivateRules.canPlaceRaidTnt(true, false, true),
            "Raid TNT allowed inside enemy private zone during active raid");

        // Temporary raider block placement rules (any non-core, non-plain-TNT block allowed)
        check(PrivateRules.canStrangerPlaceRaidBlock("DIRT"),
            "Raider can place dirt during raid");
        check(PrivateRules.canStrangerPlaceRaidBlock("COBBLESTONE"),
            "Raider can place cobblestone during raid");
        check(PrivateRules.canStrangerPlaceRaidBlock("LADDER"),
            "Raider can place ladders during raid");
        check(PrivateRules.canStrangerPlaceRaidBlock("SCAFFOLDING"),
            "Raider can place scaffolding during raid");
        check(PrivateRules.canStrangerPlaceRaidBlock("OBSIDIAN"),
            "Raider can place obsidian during raid");
        check(PrivateRules.canStrangerPlaceRaidBlock("CHEST"),
            "Raider can place chests during raid");
        check(PrivateRules.canStrangerPlaceRaidBlock("FURNACE"),
            "Raider can place furnaces during raid");
        check(PrivateRules.canStrangerPlaceRaidBlock("PISTON"),
            "Raider can place pistons during raid");
        check(PrivateRules.canStrangerPlaceRaidBlock("RED_BED"),
            "Raider can place beds during raid");
        check(!PrivateRules.canStrangerPlaceRaidBlock("TNT"),
            "Raider cannot place plain TNT during raid");
        check(!PrivateRules.canStrangerPlaceRaidBlock("BEDROCK"),
            "Raider cannot place bedrock during raid");
        check(!PrivateRules.canStrangerPlaceRaidBlock("LODESTONE"),
            "Raider cannot place lodestone core during raid");

        // Anti-stuck evacuation perimeter calculation (zone center (100, 200), radius 16 => [85..116] x [185..216])
        int[] outWest = PrivateRules.nearestOutsidePoint(88, 200, 100, 200, 16, 2);
        check(outWest[0] == 83 && outWest[1] == 200, "West evacuation moves to X=83 (2 blocks outside 85)");
        int[] outEast = PrivateRules.nearestOutsidePoint(114, 195, 100, 200, 16, 2);
        check(outEast[0] == 118 && outEast[1] == 195, "East evacuation moves to X=118 (2 blocks outside 116)");
        int[] outNorth = PrivateRules.nearestOutsidePoint(100, 186, 100, 200, 16, 2);
        check(outNorth[0] == 100 && outNorth[1] == 183, "North evacuation moves to Z=183 (2 blocks outside 185)");
        int[] outSouth = PrivateRules.nearestOutsidePoint(103, 215, 100, 200, 16, 2);
        check(outSouth[0] == 103 && outSouth[1] == 218, "South evacuation moves to Z=218 (2 blocks outside 216)");

        // Console guard and zero-operator policy rules
        check(!ConsoleGuardRules.isAllowedOpName("Danila_Teenager"),
            "Danila_Teenager is not allowed operator (zero-OP policy)");
        check(!ConsoleGuardRules.isAllowedOpName("danila_teenager"),
            "No lowercase operator bypass allowed");
        check(!ConsoleGuardRules.isAllowedOpName("CyclicOFF"),
            "CyclicOFF is not allowed operator");
        check(!ConsoleGuardRules.isAllowedOpName(null),
            "Null name is not allowed operator");

        check(ConsoleGuardRules.isOpGrantCommand("/op CyclicOFF"),
            "/op command detected");
        check(ConsoleGuardRules.isOpGrantCommand("minecraft:op somebody"),
            "Namespaced minecraft:op detected");
        check(ConsoleGuardRules.isOpGrantCommand("/deop Danila_Teenager"),
            "/deop command detected");
        check(!ConsoleGuardRules.isOpGrantCommand("/list"),
            "/list is not an operator command");

        check(!ConsoleGuardRules.isConsoleUnlockCommand("unlock wrong-pass"),
            "Wrong console unlock passphrase is rejected");
        check(!ConsoleGuardRules.isConsoleUnlockCommand("op CyclicOFF"),
            "Non-unlock command is rejected");

        // Multi-core private zone clustering, fuel merging & primary dismantle handoff
        var clusterOwner = UUID.randomUUID();
        var otherOwner = UUID.randomUUID();
        var core1 = new PlacedPrivateBlock(
            "c1", clusterOwner, "ClusterOwner", 1, "world", 0, 64, 0, true,
            48, 0L, 4, 0L, 0L, 0L, 21600L, List.of()
        );
        var core2 = new PlacedPrivateBlock(
            "c2", clusterOwner, "ClusterOwner", 2, "world", 20, 64, 15, true,
            8, 0L, 1, 7200L, 0L, 0L, 0L, List.of()
        );
        var core3Distant = new PlacedPrivateBlock(
            "c3", clusterOwner, "ClusterOwner", 3, "world", 500, 64, 500, true,
            8, 0L, 1, 3600L, 0L, 0L, 0L, List.of()
        );
        var neighborOtherOwner = new PlacedPrivateBlock(
            "other", otherOwner, "Neighbor", 1, "world", 5, 64, 5, true,
            8, 0L, 1, 3600L, 0L, 0L, 0L, List.of()
        );

        var allCores = new ArrayList<>(List.of(core1, core2, core3Distant, neighborOtherOwner));
        PrivateClusterRules.recomputeClusters(allCores);
        check(core1.isClusterPrimary && core1.clusterCoreCount == 2,
            "Nearby core 1 and core 2 form 2-core cluster with smallest blockIndex as primary");
        check(!core2.isClusterPrimary && core2.clusterPrimary == core1 && core2.totalFuelSeconds() == 0L,
            "Secondary core merges its fuel into primary and zeros own fuel");
        check(core1.tier4Seconds == 21600L && core1.tier1Seconds == 7200L && core1.radius == 128,
            "2-core cluster at Tier 4 expands radius to 128 (16x16 chunks)");
        check(core3Distant.isClusterPrimary && core3Distant.clusterCoreCount == 1 && core3Distant.radius == 8,
            "Distant core of same owner stays independent");
        check(neighborOtherOwner.isClusterPrimary && neighborOtherOwner.clusterCoreCount == 1,
            "Different owner core stays independent even nearby");

        // Move core 3 inside expanded 2-core cluster radius (radius 128 -> x=90)
        core3Distant.x = 90;
        core3Distant.z = 90;
        PrivateClusterRules.recomputeClusters(allCores);
        check(core1.clusterCoreCount == 3 && core1.radius == 240,
            "3rd core inside expanded zone grows cluster to 3 cores and radius 240 (30x30 chunks)");
        check(core1.tier1Seconds == 10800L && core3Distant.totalFuelSeconds() == 0L,
            "3rd core fuel merges into shared cluster tank");

        // Dismantle primary core #1 -> fuel must transfer to remaining core #2 and radius shrink to 2-core Tier 4 (128)
        var nextPrimary = PrivateClusterRules.preparePrimaryDismantle(core1, allCores);
        check(nextPrimary == core2, "Dismantling primary core hands cluster off to smallest remaining core #2");
        core1.placed = false;
        PrivateClusterRules.recomputeClusters(allCores);
        check(core2.isClusterPrimary && core2.clusterCoreCount == 2 && core2.radius == 128,
            "Remaining cluster keeps 2 cores and shrinks radius cleanly to 128");
        check(core2.tier4Seconds == 21600L && core2.tier1Seconds == 10800L && core1.totalFuelSeconds() == 0L,
            "Shared fuel preserved on new primary and cleared on dismantled core");

        // Dismantling a solo core must keep its own fuel untouched
        var soloNext = PrivateClusterRules.preparePrimaryDismantle(neighborOtherOwner, allCores);
        check(soloNext == null && neighborOtherOwner.tier1Seconds == 3600L,
            "Dismantling solo core preserves its fuel on itself");

        // Fuel cap check during merge
        core2.tier4Seconds = FuelRules.maxStoredFuel() - 100L;
        core3Distant.placed = true;
        core3Distant.tier4Seconds = 5000L;
        PrivateClusterRules.recomputeClusters(allCores);
        check(core2.tier4Seconds == FuelRules.maxStoredFuel(),
            "Cluster fuel merge respects MAX_STORED_FUEL cap");

        // Raid restoration & water preservation invariants
        var breach = new ActiveBreach("zone-1", System.currentTimeMillis() + 60_000L);
        var originalWater = new BreachedBlock(null, null);
        var replacedLater = new BreachedBlock(null, null);
        check(breach.recordIfAbsent("world:10:64:20", originalWater),
            "First replaced block (e.g. WATER under raider block) is recorded");
        check(!breach.recordIfAbsent("world:10:64:20", replacedLater),
            "Subsequent explosion/replacement on same key cannot overwrite original saved block");
        check(breach.restoredBlocksByKey.get("world:10:64:20") == originalWater,
            "Original water record survives intact for post-raid restoration");
        check(BreachRestoreRules.restorePassPriority("STONE", true)
            < BreachRestoreRules.restorePassPriority("TORCH", false),
            "Solid blocks restore before non-solid attachments");

        // DM rules & Scoreboard helpers
        check(DmRules.sanitizeMessage("  §hello §world  ").equals("hello world"),
            "DM sanitizer strips section signs and trims whitespace");
        check(!DmRules.isValidMessage(""), "Empty DM rejected");
        check(!DmRules.isValidMessage("x".repeat(257)), "Overlong DM rejected");
        check(DmRules.isValidMessage("x".repeat(256)), "256-char DM accepted");
        check(!DmRules.isValidTarget("Danila_Teenager", "danila_teenager"),
            "Self DM rejected case-insensitively");
        check(!DmRules.isValidTarget("Steve", ""), "Empty DM target rejected");
        check(!DmRules.isValidTarget("Steve", "a".repeat(65)), "Too long DM target rejected");
        check(DmRules.isValidTarget("Steve", "Alex"), "Valid DM target accepted");
        check(!DmRules.isValidTarget(".BedrockUser", ".bedrockuser"),
            "Bedrock self DM rejected case-insensitively");
        check(DmRules.isValidTarget("JavaPlayer", ".BedrockUser"),
            "Java -> Bedrock dotted DM target accepted");
        check(ScoreboardRules.truncateOwner("Danila_Teenager", 12).equals("Danila_Teena"),
            "Long owner names truncate cleanly for narrow scoreboard");
        check(ScoreboardRules.truncateOwner(".BedrockLongName", 12).equals(".BedrockLong"),
            "Bedrock dotted owner name truncates cleanly for narrow scoreboard");
        check(ScoreboardRules.truncateOwner("Steve", 12).equals("Steve"),
            "Short owner names remain unchanged");
        check(ScoreboardRules.formatCoins(1_000_000L).equals("1 000 000"),
            "Million coins formats cleanly with space grouping");
        check(ScoreboardRules.formatCooldown(-5L).equals("Готово"),
            "Negative cooldown renders Готово");
        check(ScoreboardRules.formatCooldown(59L).equals("59s"),
            "59s formats in seconds");
        check(ScoreboardRules.formatCooldown(60L).equals("1m 00s"),
            "60s formats as 1m 00s");

        // Exact footprint symmetry (16x16 / 256x256 blocks), adjacent cluster merge, Voronoi priority & 72h fuel cap
        int exactCountR8 = 0;
        for (int tx = -20; tx <= 20; tx++) {
            if (PrivateRules.isInside(tx, 0, 0, 0, 8)) exactCountR8++;
        }
        check(exactCountR8 == 16, "Radius 8 covers exact 16-block width (-7..+8)");
        check(PrivateRules.zonesOverlap(0, 0, 8, 12, 0, 8), "Overlapping 16x16 zones detected");
        check(!PrivateRules.zonesOverlap(0, 0, 8, 17, 0, 8), "Separated 16x16 zones do not overlap");

        var adjOwner = UUID.randomUUID();
        var adj1 = new PlacedPrivateBlock("a1", adjOwner, "Adj", 1, "world", 0, 64, 0, true, 8, 0L, 1, 7200L, 0L, 0L, 0L, List.of());
        var adj2 = new PlacedPrivateBlock("a2", adjOwner, "Adj", 2, "world", 16, 64, 0, true, 8, 0L, 1, 0L, 0L, 0L, 0L, List.of());
        var adjAll = new ArrayList<>(List.of(adj1, adj2));
        PrivateClusterRules.recomputeClusters(adjAll);
        check(adj1.clusterCoreCount == 2 && adj2.clusterPrimary == adj1 && adj1.radius == 40,
            "Adjacent cores (chebyshev <= rangeA + rangeB) merge cleanly into 2-core cluster");

        // Union footprint protection around secondary core + Voronoi protection against foreign Tier 4 expansion
        var victimOwner = UUID.randomUUID();
        var bullyOwner = UUID.randomUUID();
        var victimCore = new PlacedPrivateBlock("v1", victimOwner, "Victim", 1, "world", 0, 64, 0, true, 8, 0L, 1, 7200L, 0L, 0L, 0L, List.of());
        var bullyCore = new PlacedPrivateBlock("b1", bullyOwner, "Bully", 1, "world", 20, 64, 0, true, 48, 0L, 4, 0L, 0L, 0L, 21600L, List.of());
        var voronoiCores = new ArrayList<>(List.of(victimCore, bullyCore));
        var protectedNearVictim = PrivateClusterRules.resolveProtectingBlock(voronoiCores, "world", 2, 0, null);
        check(protectedNearVictim == victimCore, "Closer original owner wins Voronoi check over foreign Tier 4 expansion");

        var protectedNearSec = PrivateClusterRules.resolveProtectingBlock(adjAll, "world", 50, 0, null);
        check(protectedNearSec == adj1, "Secondary cluster core extends union protection centered on secondary core");

        var dormantOwner = UUID.randomUUID();
        var dormantCore = new PlacedPrivateBlock("d1", dormantOwner, "Dormant", 1, "world", 200, 64, 200, true, 8, 0L, 1, 0L, 0L, 0L, 0L, List.of());
        var bullyNearDormant = new PlacedPrivateBlock("b2", bullyOwner, "Bully", 2, "world", 212, 64, 200, true, 48, 0L, 4, 0L, 0L, 0L, 21600L, List.of());
        var dormantContest = new ArrayList<>(List.of(dormantCore, bullyNearDormant));
        check(PrivateClusterRules.resolveProtectingBlock(dormantContest, "world", 201, 201, null) == dormantCore,
            "Dormant core keeps 3x3 buffer protected around its lodestone");
        check(PrivateClusterRules.resolveProtectingBlock(dormantContest, "world", 203, 200, null) == null,
            "Foreign expanded zone cannot claim another owner's dormant 1-chunk core reserve");

        var capTest = new PlacedPrivateBlock("cap", adjOwner, "Cap", 1, "world", 0, 64, 0, true, 8, 0L, 1, FuelRules.maxStoredFuel(), 0L, 0L, 0L, List.of());
        check(!capTest.canDepositCrystal(1), "Tier 1 rejects deposit at 72h cap");
        check(capTest.canDepositCrystal(2), "Tier 2 still accepts deposit when empty");
        capTest.addFuel(1, 7200L);
        check(capTest.tier1Seconds == FuelRules.maxStoredFuel(), "addFuel clamps at 72h cap");

        check(CasinoRules.isInsideCasinoZone("world", 7, 156, -57), "Casino corner (7,156,-57) is inside");
        check(CasinoRules.isInsideCasinoZone("world", -7, 162, -35), "Casino corner (-7,162,-35) is inside");
        check(CasinoRules.isInsideCasinoZone("world", 0, 159, -46), "Casino center is inside");
        check(!CasinoRules.isInsideCasinoZone("world", -8, 156, -57), "X=-8 is outside casino zone");
        check(!CasinoRules.isInsideCasinoZone("world", 7, 155, -57), "Y=155 is outside casino zone");
        check(!CasinoRules.isInsideCasinoZone("world", 0, 160, -34), "Z=-34 is outside casino zone");
        check(!CasinoRules.isInsideCasinoZone("world_nether", 0, 159, -46), "Nether is outside casino zone");

        ChatRoleTest.run();
        PickaxeReturnTest.run();
        ChatLimitTest.run();
        RaidRestoreTest.runChecks();
        OrebfuscatorBridgeTest.runChecks();

        System.out.println("Inventory NBT regression checks passed");
    }
}
