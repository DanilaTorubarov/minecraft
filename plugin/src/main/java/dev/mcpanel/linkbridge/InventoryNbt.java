package dev.mcpanel.linkbridge;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.security.MessageDigest;
import java.util.TreeMap;
import java.util.HexFormat;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.bukkit.entity.Player;
import org.bukkit.inventory.Inventory;

/** Bounded NBT codec. Keeps every player tag, and atomically replaces only the
 * selected inventory entry plus a replay receipt in Bukkit's persistent data. */
final class InventoryNbt {
    static final String RECEIPT = "linkbridge:inventory_delete";
    record Tag(int type, Object value) {}
    record Tags(int type, List<Tag> values) {}
    final Map<String, Tag> root;
    private InventoryNbt(Map<String, Tag> root) { this.root = root; }
    static Map<String, Tag> compound(Tag tag) throws IOException {
        if (tag == null || tag.type != 10) throw new IOException("Expected compound");
        @SuppressWarnings("unchecked") var map = (Map<String, Tag>) tag.value;
        return map;
    }
    static InventoryNbt read(byte[] compressed) throws IOException {
        try (var gzip = new GZIPInputStream(new ByteArrayInputStream(compressed))) {
            byte[] bytes = gzip.readNBytes(16 * 1024 * 1024 + 1);
            if (bytes.length > 16 * 1024 * 1024) throw new IOException("Player data too large");
            var in = new DataInputStream(new ByteArrayInputStream(bytes));
            if (in.readUnsignedByte() != 10) throw new IOException("Invalid NBT root");
            in.readUTF();
            var result = new InventoryNbt(compound(readTag(in, 10, 0)));
            if (in.available() != 0) throw new IOException("Trailing NBT");
            return result;
        }
    }
    static int length(DataInputStream in) throws IOException {
        int n = in.readInt();
        if (n < 0 || n > 1048576) throw new IOException("Invalid NBT length");
        return n;
    }
    private static Tag readTag(DataInputStream in, int type, int depth) throws IOException {
        if (depth > 64) throw new IOException("NBT nesting limit");
        Object value = switch (type) {
            case 1 -> in.readByte(); case 2 -> in.readShort(); case 3 -> in.readInt();
            case 4 -> in.readLong(); case 5 -> in.readFloat(); case 6 -> in.readDouble();
            case 7 -> { byte[] a = new byte[length(in)]; in.readFully(a); yield a; }
            case 8 -> in.readUTF();
            case 9 -> {
                int child = in.readUnsignedByte(), count = length(in);
                if (child == 0 && count != 0) throw new IOException("Invalid list");
                var list = new ArrayList<Tag>();
                for (int i=0; i<count; i++) list.add(readTag(in, child, depth+1));
                yield new Tags(child, list);
            }
            case 10 -> {
                var map = new TreeMap<String, Tag>();
                int child;
                while ((child = in.readUnsignedByte()) != 0) {
                    String name = in.readUTF();
                    if (map.put(name, readTag(in, child, depth+1)) != null) throw new IOException("Duplicate tag");
                }
                yield map;
            }
            case 11 -> { int[] a = new int[length(in)]; for(int i=0;i<a.length;i++) a[i]=in.readInt(); yield a; }
            case 12 -> { long[] a = new long[length(in)]; for(int i=0;i<a.length;i++) a[i]=in.readLong(); yield a; }
            default -> throw new IOException("Unknown NBT type");
        };
        return new Tag(type, value);
    }
    private static void writeTag(DataOutputStream out, Tag tag) throws IOException {
        switch(tag.type) {
            case 1 -> out.writeByte((Byte)tag.value); case 2 -> out.writeShort((Short)tag.value);
            case 3 -> out.writeInt((Integer)tag.value); case 4 -> out.writeLong((Long)tag.value);
            case 5 -> out.writeFloat((Float)tag.value); case 6 -> out.writeDouble((Double)tag.value);
            case 7 -> { var a=(byte[])tag.value; out.writeInt(a.length); out.write(a); }
            case 8 -> out.writeUTF((String)tag.value);
            case 9 -> {
                var a=(Tags)tag.value;
                int elemType = (a.type == 0 && !a.values.isEmpty()) ? a.values.get(0).type : a.type;
                out.writeByte(elemType);
                out.writeInt(a.values.size());
                for(var t:a.values) writeTag(out,t);
            }
            case 10 -> {
                for(var entry:new TreeMap<>(compound(tag)).entrySet()) {
                    out.writeByte(entry.getValue().type); out.writeUTF(entry.getKey()); writeTag(out,entry.getValue());
                }
                out.writeByte(0);
            }
            case 11 -> { var a=(int[])tag.value; out.writeInt(a.length); for(int n:a) out.writeInt(n); }
            case 12 -> { var a=(long[])tag.value; out.writeInt(a.length); for(long n:a) out.writeLong(n); }
            default -> throw new IOException("Unknown NBT type");
        }
    }
    byte[] bytes() throws IOException {
        var buffer = new ByteArrayOutputStream();
        try(var out=new DataOutputStream(new GZIPOutputStream(buffer))) {
            out.writeByte(10); out.writeUTF(""); writeTag(out,new Tag(10,root));
        }
        return buffer.toByteArray();
    }
    static String fingerprint(byte[] item) throws Exception { return fingerprint(read(item).root); }
    static String fingerprint(Map<String, Tag> item) throws Exception {
        var normalized = new TreeMap<>(item);
        normalized.remove("DataVersion"); normalized.remove("Slot"); normalized.remove("slot");
        var buffer = new ByteArrayOutputStream();
        writeTag(new DataOutputStream(buffer), new Tag(10,normalized));
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(buffer.toByteArray()));
    }
    Tags inventory() throws IOException {
        Tag tag = root.get("Inventory");
        if(tag == null) tag = root.get("inventory");
        if(tag == null) return new Tags(10,new ArrayList<>());
        if(tag.type != 9) throw new IOException("Unsupported inventory format");
        Tags tags = (Tags)tag.value;
        if(tags.type != 10 && !(tags.type == 0 && tags.values.isEmpty())) throw new IOException("Unsupported inventory entries");
        return tags;
    }
    static int slot(Map<String, Tag> entry) throws IOException {
        Tag tag = entry.getOrDefault("Slot",entry.get("slot"));
        if(tag == null || !(tag.value instanceof Number n)) throw new IOException("Unsupported slot format");
        int raw = n.intValue() & 255;
        if(raw <= 35) return raw;
        if(raw >= 100 && raw <= 103) return raw - 64;
        if(raw == 150) return 40;
        throw new IOException("Unsupported inventory slot");
    }
    static Map<String, Tag> item(Map<String, Tag> entry) throws IOException {
        return entry.containsKey("item") ? compound(entry.get("item")) : entry;
    }
    // Since 1.21.5, armor and off hand are in the equipment compound,
    // while storage remains in Inventory. Never treat those as empty storage.
    static final String[] EQUIPMENT = {"feet", "legs", "chest", "head", "offhand"};
    Map<Integer, Map<String,Tag>> slots() throws IOException {
        var result = new TreeMap<Integer,Map<String,Tag>>();
        for(var tag:inventory().values) {
            var entry = compound(tag);
            if(result.put(slot(entry),item(entry)) != null) throw new IOException("Duplicate slot");
        }
        if(root.containsKey("equipment")) {
            var equipment = compound(root.get("equipment"));
            for(int i=0;i<EQUIPMENT.length;i++) {
                var entry = equipment.get(EQUIPMENT[i]);
                if(entry != null && result.put(i+36,compound(entry)) != null) throw new IOException("Duplicate equipment");
            }
        }
        return result;
    }
    Map<Integer, Map<String, Tag>> enderSlots() throws IOException {
        var result = new TreeMap<Integer, Map<String, Tag>>();
        Tag tag = root.get("EnderItems");
        if (tag == null) return result;
        if (tag.type != 9) throw new IOException("Unsupported EnderItems format");
        Tags tags = (Tags) tag.value;
        if (tags.type != 10 && !(tags.type == 0 && tags.values.isEmpty())) throw new IOException("Unsupported EnderItems entries");
        for (var child : tags.values) {
            var entry = compound(child);
            Tag slotTag = entry.getOrDefault("Slot", entry.get("slot"));
            if (slotTag == null || !(slotTag.value instanceof Number n)) continue;
            int s = n.intValue() & 255;
            if (s >= 0 && s < 27) result.put(s, item(entry));
        }
        return result;
    }
    boolean delete(int index, String expected, String id) throws Exception {
        if((id + ":deleted").equals(receipt())) return true;
        if((id + ":conflict").equals(receipt())) return false;
        var current = slots().get(index);
        if(current == null || !expected.equals(fingerprint(current))) {
            receipt(id + ":conflict");
            return false;
        }
        if(index >= 36 && root.containsKey("equipment")
            && compound(root.get("equipment")).containsKey(EQUIPMENT[index-36])) {
            compound(root.get("equipment")).remove(EQUIPMENT[index-36]);
        } else {
            inventory().values.removeIf(tag -> {
                try { return slot(compound(tag)) == index; }
                catch(IOException error) { throw new java.io.UncheckedIOException(error); }
            });
        }
        receipt(id + ":deleted");
        return true;
    }
    // Lossless partial escrow / insertion in the modern saved-player layout.
    void replaceMarketItem(int index, Map<String,Tag> replacement) throws IOException {
        if(index<0 || index>40) throw new IOException("Invalid slot");
        if(index>=36 && root.containsKey("equipment")) {
            var equipment=compound(root.get("equipment"));
            if(replacement==null) equipment.remove(EQUIPMENT[index-36]);
            else {
                var copy=new TreeMap<>(replacement); copy.remove("DataVersion"); copy.remove("Slot"); copy.remove("slot");
                equipment.put(EQUIPMENT[index-36],new Tag(10,copy));
            }
        } else {
            String invKey = (root.containsKey("inventory") && !root.containsKey("Inventory")) ? "inventory" : "Inventory";
            Tags entries=inventory();
            if(!root.containsKey(invKey)) root.put(invKey,new Tag(9,entries));
            entries.values.removeIf(tag -> {
                try { return slot(compound(tag))==index; }
                catch(IOException error) { throw new java.io.UncheckedIOException(error); }
            });
            if(replacement!=null) {
                var copy=new TreeMap<>(replacement); copy.remove("DataVersion"); copy.remove("slot");
                copy.put("Slot",new Tag(1,(byte)(index<36?index:index==40?150:index+64)));
                entries.values.add(new Tag(10,copy));
                if(entries.type == 0) {
                    root.put(invKey, new Tag(9, new Tags(10, entries.values)));
                }
            }
        }
    }
    String economyReceipt() throws IOException {
        Tag values=root.get("BukkitValues");if(values==null)return "";
        Tag value=compound(values).get("linkbridge:economy_task");
        return value!=null&&value.type==8?(String)value.value:"";
    }
    /** Saved on the death screen: what is put in now is gone after respawning. */
    boolean dead() {
        Tag health = root.get("Health");
        return health != null && health.value instanceof Number amount && amount.floatValue() <= 0f;
    }
    String marketReceipt() throws IOException {
        Tag values=root.get("BukkitValues");
        if(values==null) return "";
        Tag value=compound(values).get("linkbridge:marketplace");
        return value!=null && value.type==8 ? (String)value.value : "";
    }
    void marketReceipt(String receipt) throws IOException {
        if(!root.containsKey("BukkitValues")) root.put("BukkitValues",new Tag(10,new TreeMap<String,Tag>()));
        compound(root.get("BukkitValues")).put("linkbridge:marketplace",new Tag(8,receipt));
    }
    String receipt() throws IOException {
        Tag values = root.get("BukkitValues");
        if(values == null) return "";
        Tag receipt = compound(values).get(RECEIPT);
        return receipt != null && receipt.type == 8 ? (String)receipt.value : "";
    }
    void receipt(String id) throws IOException {
        if(!root.containsKey("BukkitValues")) root.put("BukkitValues",new Tag(10,new TreeMap<String,Tag>()));
        compound(root.get("BukkitValues")).put(RECEIPT,new Tag(8,id));
    }
    byte[] itemBytes(Map<String,Tag> item) throws IOException {
        var copy = new TreeMap<>(item);
        copy.remove("Slot"); copy.remove("slot");
        Tag version = root.get("DataVersion");
        if(version == null) throw new IOException("Missing data version");
        copy.put("DataVersion",version);
        return new InventoryNbt(copy).bytes();
    }
    void save(Path file) throws IOException {
        Path staged = Files.createTempFile(file.getParent(), ".linkbridge-", ".dat");
        try {
            try(var channel=java.nio.channels.FileChannel.open(staged,StandardOpenOption.WRITE)) {
                var buffer=java.nio.ByteBuffer.wrap(bytes());
                while(buffer.hasRemaining()) channel.write(buffer);
                channel.force(true);
            }
            Files.copy(file,file.resolveSibling(file.getFileName()+".linkbridge-backup"),StandardCopyOption.REPLACE_EXISTING);
            Files.move(staged,file,StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
        } finally { Files.deleteIfExists(staged); }
    }
}
