package net.imprex.orebfuscator.api;

import java.util.Collection;
import org.bukkit.block.Block;

/** Test copy of the public Orebfuscator 5.6.2 service signature. Never packaged in the jar. */
public interface OrebfuscatorService {
    void deobfuscate(Collection<? extends Block> blocks);
}
