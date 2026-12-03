-- Grant website admin rights to cyclicOFF (matching website login/nickname or linked Minecraft username).
UPDATE users
   SET is_admin = TRUE
 WHERE LOWER(login) = 'cyclicoff'
    OR LOWER(login_displayed) = 'cyclicoff'
    OR LOWER(displayed_nickname) = 'cyclicoff'
    OR id IN (
        SELECT user_id
          FROM minecraft_accounts
         WHERE LOWER(username) = 'cyclicoff'
    );
