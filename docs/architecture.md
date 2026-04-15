# 🏗️ Architecture Diagram

```
          +------------------+
          |   Pyth Oracle    |
          +------------------+
                   |
          +------------------+
          | Switchboard      |
          +------------------+
                   |
                   v
        +----------------------+
        |  Aggregator (Rust)   |
        |  - Median Logic      |
        |  - Outlier Removal   |
        +----------------------+
                   |
         ---------------------
         |                   |
         v                   v
+----------------+   +-------------------+
| Redis Cache    |   | PostgreSQL        |
| (Fast Reads)   |   | (Historical Data) |
+----------------+   +-------------------+
         |
         v
+------------------------+
| API Layer (Node.js)    |
| REST + WebSocket       |
+------------------------+
         |
         v
+------------------------+
| Frontend / Client      |
+------------------------+
```