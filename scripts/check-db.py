import sqlite3
import os

db_path = os.path.expandvars(r"%APPDATA%\com.musicstudio.manager\music_studio.db")
print("Target DB path:", db_path)
print("DB exists:", os.path.exists(db_path))

if os.path.exists(db_path):
    conn = sqlite3.connect(db_path)
    cur = conn.cursor()
    tables = [r[0] for r in cur.execute("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name").fetchall()]
    print("Tables found:", len(tables), tables)
    
    tags_count = cur.execute("SELECT COUNT(*) FROM tags").fetchone()[0]
    print("Seeded tags count:", tags_count)
    
    ws_count = cur.execute("SELECT COUNT(*) FROM workspaces").fetchone()[0]
    print("Seeded workspaces count:", ws_count)
    
    conn.close()
