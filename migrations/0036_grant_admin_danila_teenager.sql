-- Grant website admin rights to Danila_Teenager (matching website login/nickname or linked Minecraft username).
UPDATE users
   SET is_admin = TRUE
 WHERE LOWER(login) = 'danila_teenager'
    OR LOWER(login_displayed) = 'danila_teenager'
    OR LOWER(displayed_nickname) = 'danila_teenager'
    OR id IN (
        SELECT user_id
          FROM minecraft_accounts
         WHERE LOWER(username) = 'danila_teenager'
    );
