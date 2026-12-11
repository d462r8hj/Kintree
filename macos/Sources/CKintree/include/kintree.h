/* Kintree core – C interface.
 *
 * Every call takes a UTF-8 JSON request {"cmd": "...", ...} and returns a UTF-8 JSON reply
 *   {"ok": true,  "data": ...}   or   {"ok": false, "error": "..."}
 * The reply is owned by the library: release it with kt_free. The open family tree (one per
 * process) and its undo/redo history live inside the library; calls are serialised internally,
 * so they may come from any thread. Commands: docs/core-api.md.
 *
 * Windows: kintree_core.dll   macOS / iOS: libkintree_core.a   Linux: libkintree_core.so
 */
#ifndef KINTREE_H
#define KINTREE_H

#ifdef __cplusplus
extern "C" {
#endif

char *kt_call(const char *request_json);
void kt_free(char *reply);

#ifdef __cplusplus
}
#endif

#endif /* KINTREE_H */
