// Embeds CPython (BeeWare Python-Apple-support) and exposes a tiny C API to Swift.

#include <Python/Python.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "PythonBridge.h"

static unidown_js_evaluator g_js_evaluator = NULL;
static int g_initialized = 0;

void unidown_set_js_evaluator(unidown_js_evaluator evaluator) { g_js_evaluator = evaluator; }

// ---------------------------------------------------------------------------
// unidown_native: native helpers importable from Python
// ---------------------------------------------------------------------------
static PyObject *native_run_js(PyObject *self, PyObject *args) {
    const char *code = NULL;
    if (!PyArg_ParseTuple(args, "s", &code)) return NULL;
    if (!g_js_evaluator) {
        PyErr_SetString(PyExc_RuntimeError, "No JavaScript engine registered");
        return NULL;
    }
    char *out = NULL;
    Py_BEGIN_ALLOW_THREADS
    out = g_js_evaluator(code);
    Py_END_ALLOW_THREADS
    if (!out) {
        PyErr_SetString(PyExc_RuntimeError, "JavaScript evaluation failed");
        return NULL;
    }
    PyObject *result = PyUnicode_DecodeUTF8(out, (Py_ssize_t)strlen(out), "replace");
    free(out);
    return result;
}

static PyMethodDef native_methods[] = {
    {"run_js", native_run_js, METH_VARARGS, "Run JavaScript in JavaScriptCore; returns console.log output."},
    {NULL, NULL, 0, NULL},
};

static struct PyModuleDef native_module = {
    PyModuleDef_HEAD_INIT, "unidown_native", NULL, -1, native_methods,
};

static PyObject *PyInit_unidown_native(void) { return PyModule_Create(&native_module); }

// ---------------------------------------------------------------------------
// Startup
// ---------------------------------------------------------------------------
static char *dup_printf(const char *fmt, const char *a, const char *b) {
    size_t n = strlen(fmt) + (a ? strlen(a) : 0) + (b ? strlen(b) : 0) + 1;
    char *s = malloc(n);
    if (s) snprintf(s, n, fmt, a ? a : "", b ? b : "");
    return s;
}

static int append_path(PyConfig *config, const char *path) {
    wchar_t *w = Py_DecodeLocale(path, NULL);
    if (!w) return -1;
    PyStatus status = PyWideStringList_Append(&config->module_search_paths, w);
    PyMem_RawFree(w);
    return PyStatus_Exception(status) ? -1 : 0;
}

int unidown_python_init(const char *resource_path, char **error_out) {
    if (g_initialized) return 0;

    if (PyImport_AppendInittab("unidown_native", PyInit_unidown_native) == -1) {
        if (error_out) *error_out = strdup("Couldn't register native module");
        return -1;
    }

    char version[32];
    snprintf(version, sizeof version, "python%d.%d", PY_MAJOR_VERSION, PY_MINOR_VERSION);

    PyConfig config;
    PyStatus status;
    PyConfig_InitIsolatedConfig(&config);
    config.buffered_stdio = 0;
    config.write_bytecode = 0;
    config.install_signal_handlers = 0;
    config.module_search_paths_set = 1;
#if PY_VERSION_HEX >= 0x030E0000
    config.use_system_logger = 1;  // route print/log output to the Apple system log
#endif

    char home[4096], buf[4096];
    snprintf(home, sizeof home, "%s/python", resource_path);
    status = PyConfig_SetBytesString(&config, &config.home, home);
    if (PyStatus_Exception(status)) goto fail;

    const char *subdirs[] = {"python/lib/%s", "python/lib/%s/lib-dynload", "app", "app_packages"};
    for (size_t i = 0; i < sizeof subdirs / sizeof subdirs[0]; i++) {
        char rel[256];
        snprintf(rel, sizeof rel, subdirs[i], version);
        snprintf(buf, sizeof buf, "%s/%s", resource_path, rel);
        if (append_path(&config, buf) != 0) {
            PyConfig_Clear(&config);
            if (error_out) *error_out = dup_printf("Couldn't add path %s%s", buf, NULL);
            return -1;
        }
    }

    status = Py_InitializeFromConfig(&config);
    if (PyStatus_Exception(status)) goto fail;
    PyConfig_Clear(&config);

    g_initialized = 1;
    // Release the GIL: every later call re-acquires it with PyGILState_Ensure.
    PyEval_SaveThread();
    return 0;

fail:
    if (error_out) *error_out = dup_printf("Python failed to start: %s%s", status.err_msg ? status.err_msg : "unknown", NULL);
    PyConfig_Clear(&config);
    return -1;
}

// ---------------------------------------------------------------------------
// Calls
// ---------------------------------------------------------------------------
static char *error_json(const char *prefix) {
    // Builds {"ok": false, "error": "<prefix>: <traceback>"} using Python's json module.
    PyObject *exc = PyErr_GetRaisedException();
    char *result = NULL;
    PyObject *tb_mod = PyImport_ImportModule("traceback");
    PyObject *json_mod = PyImport_ImportModule("json");
    PyObject *text = NULL;
    if (tb_mod && exc) {
        PyObject *lines = PyObject_CallMethod(tb_mod, "format_exception", "O", exc);
        if (lines) {
            PyObject *empty = PyUnicode_FromString("");
            text = PyUnicode_Join(empty, lines);
            Py_XDECREF(empty);
            Py_DECREF(lines);
        }
    }
    if (json_mod) {
        PyObject *msg = PyUnicode_FromFormat("%s: %U", prefix, text ? text : PyUnicode_FromString("unknown error"));
        PyObject *dict = Py_BuildValue("{s:O,s:O}", "ok", Py_False, "error", msg ? msg : Py_None);
        PyObject *dumped = dict ? PyObject_CallMethod(json_mod, "dumps", "O", dict) : NULL;
        if (dumped) {
            const char *s = PyUnicode_AsUTF8(dumped);
            if (s) result = strdup(s);
            Py_DECREF(dumped);
        }
        Py_XDECREF(dict);
        Py_XDECREF(msg);
    }
    PyErr_Clear();
    Py_XDECREF(text);
    Py_XDECREF(tb_mod);
    Py_XDECREF(json_mod);
    Py_XDECREF(exc);
    return result ? result : strdup("{\"ok\": false, \"error\": \"Internal error\"}");
}

char *unidown_python_call(const char *function, const char *argument) {
    if (!g_initialized) return strdup("{\"ok\": false, \"error\": \"Python is not running\"}");

    PyGILState_STATE gil = PyGILState_Ensure();
    char *result = NULL;
    PyObject *module = PyImport_ImportModule("unidown_bridge");
    if (!module) {
        result = error_json("Couldn't load the UniDown engine");
    } else {
        PyObject *fn = PyObject_GetAttrString(module, function);
        if (!fn) {
            result = error_json("Unknown engine function");
        } else {
            PyObject *value = PyObject_CallFunction(fn, "s", argument);
            if (!value) {
                result = error_json("Engine error");
            } else {
                const char *s = PyUnicode_Check(value) ? PyUnicode_AsUTF8(value) : NULL;
                result = s ? strdup(s) : error_json("Engine returned a non-string");
                Py_DECREF(value);
            }
            Py_DECREF(fn);
        }
        Py_DECREF(module);
    }
    PyGILState_Release(gil);
    return result;
}
