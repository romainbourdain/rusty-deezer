Responses of the Deezer web gateway, trimmed to the fields the client reads, with session tokens replaced.

| File | Source |
|---|---|
| `get_user_data_signed_out.json` | Recorded, `deezer.getUserData` without a session |
| `page_search_tracks.json` | Recorded, `deezer.pageSearch` for "daft punk" |
| `error_invalid_token.json` | Recorded, any method with a stale `api_token` |
| `get_user_data_signed_in.json` | Hand-written until a signed-in response is recorded (issue #1) |
