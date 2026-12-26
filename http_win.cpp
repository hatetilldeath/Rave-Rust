// Windows WinHTTP HTTPS helper and MachineGuid reader for Rave native auth.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <winhttp.h>
#include <vector>
#include <string>
#include <cstring>

typedef void (*HttpWriteCb)(void* ctx, const unsigned char* data, unsigned long len);

extern "C" int win_machine_guid(wchar_t* out, int cap) {
    if (!out || cap <= 0) return 0;
    out[0] = 0;
    HKEY key = nullptr;
    if (RegOpenKeyExW(HKEY_LOCAL_MACHINE, L"SOFTWARE\\Microsoft\\Cryptography", 0,
                        KEY_READ | KEY_WOW64_64KEY, &key) != ERROR_SUCCESS) {
        return 0;
    }
    DWORD type = 0;
    DWORD bytes = (DWORD)(cap * sizeof(wchar_t));
    LSTATUS rc = RegQueryValueExW(key, L"MachineGuid", nullptr, &type, (LPBYTE)out, &bytes);
    RegCloseKey(key);
    if (rc != ERROR_SUCCESS || (type != REG_SZ && type != REG_EXPAND_SZ) || bytes < sizeof(wchar_t)) {
        out[0] = 0;
        return 0;
    }
    int chars = (int)(bytes / sizeof(wchar_t));
    if (chars >= cap) chars = cap - 1;
    out[chars] = 0;
    while (chars > 0 && out[chars - 1] == 0) --chars;
    return chars;
}

static HINTERNET g_winhttp_session = nullptr;
static SRWLOCK g_winhttp_lock = SRWLOCK_INIT;
static const unsigned long long MAX_HTTP_BODY_BYTES = 16ULL * 1024ULL * 1024ULL;

static HINTERNET get_pooled_session() {
    AcquireSRWLockExclusive(&g_winhttp_lock);
    if (!g_winhttp_session) {
        g_winhttp_session = WinHttpOpen(
            L"Rave-Desktop/1.19.1",
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            WINHTTP_NO_PROXY_NAME,
            WINHTTP_NO_PROXY_BYPASS,
            0
        );
        if (!g_winhttp_session) {
            g_winhttp_session = WinHttpOpen(
                L"Rave-Desktop/1.19.1",
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                WINHTTP_NO_PROXY_NAME,
                WINHTTP_NO_PROXY_BYPASS,
                0
            );
        }
        if (g_winhttp_session) {
            DWORD decomp = WINHTTP_DECOMPRESSION_FLAG_ALL;
            WinHttpSetOption(g_winhttp_session, WINHTTP_OPTION_DECOMPRESSION, &decomp, sizeof(decomp));
        }
    }
    HINTERNET s = g_winhttp_session;
    ReleaseSRWLockExclusive(&g_winhttp_lock);
    return s;
}

extern "C" int win_http_request(
    const wchar_t* method,
    const wchar_t* url,
    const wchar_t* headers,
    const unsigned char* body,
    unsigned long body_len,
    int timeout_ms,
    unsigned long* status_out,
    wchar_t* date_out,
    int date_cap,
    HttpWriteCb on_data,
    void* ctx,
    wchar_t* err_out,
    int err_cap
) {
    if (status_out) *status_out = 0;
    if (date_out && date_cap > 0) date_out[0] = 0;
    if (err_out && err_cap > 0) err_out[0] = 0;

    auto fail = [&](const wchar_t* msg, DWORD code) -> int {
        if (err_out && err_cap > 0) {
            _snwprintf_s(err_out, (size_t)err_cap, _TRUNCATE, L"%ls (Win32 %lu)", msg, (unsigned long)code);
        }
        return -1;
    };

    if (!method || !url) return fail(L"Invalid HTTP arguments", ERROR_INVALID_PARAMETER);

    URL_COMPONENTS uc{};
    uc.dwStructSize = sizeof(uc);
    wchar_t host[256]{};
    wchar_t path[4096]{};
    uc.lpszHostName = host;
    uc.dwHostNameLength = 255;
    uc.lpszUrlPath = path;
    uc.dwUrlPathLength = 4095;
    if (!WinHttpCrackUrl(url, 0, 0, &uc)) {
        return fail(L"WinHttpCrackUrl failed", GetLastError());
    }

    HINTERNET hSession = get_pooled_session();
    if (!hSession) return fail(L"WinHttpOpen failed", GetLastError());

    int t = timeout_ms > 0 ? timeout_ms : 15000;

    HINTERNET hConnect = WinHttpConnect(hSession, host, uc.nPort, 0);
    if (!hConnect) {
        return fail(L"WinHttpConnect failed", GetLastError());
    }

    DWORD flags = (uc.nScheme == INTERNET_SCHEME_HTTPS) ? WINHTTP_FLAG_SECURE : 0;
    const wchar_t* req_path = path[0] ? path : L"/";
    HINTERNET hReq = WinHttpOpenRequest(
        hConnect,
        method,
        req_path,
        nullptr,
        WINHTTP_NO_REFERER,
        WINHTTP_DEFAULT_ACCEPT_TYPES,
        flags
    );
    if (!hReq) {
        DWORD e = GetLastError();
        WinHttpCloseHandle(hConnect);
        return fail(L"WinHttpOpenRequest failed", e);
    }
    WinHttpSetTimeouts(hReq, t, t, t, t);

    if (headers && *headers) {
        WinHttpAddRequestHeaders(hReq, headers, (DWORD)-1L, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
    }

    BOOL sent = WinHttpSendRequest(
        hReq,
        WINHTTP_NO_ADDITIONAL_HEADERS,
        0,
        body_len > 0 ? (LPVOID)body : WINHTTP_NO_REQUEST_DATA,
        body_len,
        body_len,
        0
    );
    if (!sent) {
        DWORD e = GetLastError();
        WinHttpCloseHandle(hReq);
        WinHttpCloseHandle(hConnect);
        return fail(L"WinHttpSendRequest failed", e);
    }

    if (!WinHttpReceiveResponse(hReq, nullptr)) {
        DWORD e = GetLastError();
        WinHttpCloseHandle(hReq);
        WinHttpCloseHandle(hConnect);
        return fail(L"WinHttpReceiveResponse failed", e);
    }

    DWORD status = 0;
    DWORD status_sz = sizeof(status);
    WinHttpQueryHeaders(
        hReq,
        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_HEADER_NAME_BY_INDEX,
        &status,
        &status_sz,
        WINHTTP_NO_HEADER_INDEX
    );
    if (status_out) *status_out = status;

    if (date_out && date_cap > 0) {
        DWORD dbytes = (DWORD)((date_cap - 1) * sizeof(wchar_t));
        if (!WinHttpQueryHeaders(hReq, WINHTTP_QUERY_DATE, WINHTTP_HEADER_NAME_BY_INDEX, date_out, &dbytes, WINHTTP_NO_HEADER_INDEX)) {
            date_out[0] = 0;
        } else {
            int chars = (int)(dbytes / sizeof(wchar_t));
            if (chars >= date_cap) chars = date_cap - 1;
            date_out[chars] = 0;
        }
    }

    unsigned char buf[16384];
    DWORD avail = 0;
    unsigned long long total_read = 0;
    for (;;) {
        avail = 0;
        if (!WinHttpQueryDataAvailable(hReq, &avail)) {
            DWORD e = GetLastError();
            WinHttpCloseHandle(hReq);
            WinHttpCloseHandle(hConnect);
            return fail(L"WinHttpQueryDataAvailable failed", e);
        }
        if (avail == 0) break;
        DWORD to_read = avail > sizeof(buf) ? (DWORD)sizeof(buf) : avail;
        DWORD read_now = 0;
        if (!WinHttpReadData(hReq, buf, to_read, &read_now)) {
            DWORD e = GetLastError();
            WinHttpCloseHandle(hReq);
            WinHttpCloseHandle(hConnect);
            return fail(L"WinHttpReadData failed", e);
        }
        if (read_now == 0) break;
        total_read += read_now;
        if (total_read > MAX_HTTP_BODY_BYTES) {
            WinHttpCloseHandle(hReq);
            WinHttpCloseHandle(hConnect);
            return fail(L"HTTP response exceeded size limit", ERROR_NOT_ENOUGH_MEMORY);
        }
        if (on_data) on_data(ctx, buf, read_now);
    }

    WinHttpCloseHandle(hReq);
    WinHttpCloseHandle(hConnect);
    return 0;
}
