-- Clear cached flat 2D item/block textures so LinkBridge re-uploads the new
-- 1-to-1 rendered 3D GUI icons (blocks, shulker boxes, beds, shields, etc.).
DELETE FROM item_icons;
