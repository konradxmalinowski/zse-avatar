"""Make browsers revalidate the web client on every load, so an update never hides behind a cached index.html.

Registered as an on_response_prepare hook: unlike middlewares it can be added after the app was built, and it also
sees static files and redirects raised as exceptions. ETag/Last-Modified from the static handler stay in place,
so an unchanged file still costs only a 304.
"""
_REVALIDATE_TYPES = {"text/html", "text/css", "text/javascript", "application/javascript"}
_ENTRY_PATHS = {"/", "/zse", "/zse/"}


def cache_control_for(path, content_type, status=200, current=None):
    """Return the Cache-Control value to set, or None to leave the response alone."""
    if current:   # e.g. no-store on JSON endpoints
        return None
    if path in _ENTRY_PATHS and 300 <= status < 400:
        return "no-cache"
    if not path.startswith("/zse/"):
        return None
    kind = (content_type or "").split(";")[0].strip().lower()
    return "no-cache" if kind in _REVALIDATE_TYPES else None


async def _on_response_prepare(request, response):
    value = cache_control_for(request.path, response.content_type, response.status,
                              response.headers.get("Cache-Control"))
    if value:
        response.headers["Cache-Control"] = value


def install(app):
    app.on_response_prepare.append(_on_response_prepare)
