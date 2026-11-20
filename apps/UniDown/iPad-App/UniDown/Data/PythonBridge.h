#ifndef UNIDOWN_PYTHON_BRIDGE_H
#define UNIDOWN_PYTHON_BRIDGE_H

/// Evaluates a JavaScript program and returns everything it printed with
/// console.log, as a malloc'd UTF-8 string (freed by the bridge).
typedef char *_Nullable (*unidown_js_evaluator)(const char *_Nonnull code);

/// Must be called before unidown_python_init.
void unidown_set_js_evaluator(unidown_js_evaluator _Nullable evaluator);

/// Starts the embedded interpreter. `resource_path` is the app bundle path.
/// Returns 0 on success; otherwise *error_out receives a malloc'd message.
int unidown_python_init(const char *_Nonnull resource_path, char *_Nullable *_Nullable error_out);

/// Calls `unidown_bridge.<function>(argument)` and returns its string result
/// (malloc'd; free it with free()). Safe to call from any thread.
char *_Nonnull unidown_python_call(const char *_Nonnull function, const char *_Nonnull argument);

#endif
