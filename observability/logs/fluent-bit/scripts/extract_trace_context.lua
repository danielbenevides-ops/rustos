-- Fluent Bit Lua Script: Extract W3C TraceContext from logs
-- This script extracts traceparent and tracestate headers from log entries
-- and adds them as structured fields for correlation with traces

function extract_trace_context(tag, timestamp, record)
    local new_record = record

    -- Try to extract from various common log fields
    local traceparent = nil
    local tracestate = nil

    -- Check common field names for trace context
    local trace_fields = {
        "traceparent", "trace_parent", "trace_parent_id",
        "tracestate", "trace_state", "trace_state_id",
        "trace_id", "span_id", "parent_span_id",
        "x-b3-traceid", "x-b3-spanid", "x-b3-parentspanid",
        "x-amzn-trace-id", "x-cloud-trace-context"
    }

    for _, field in ipairs(trace_fields) do
        if record[field] then
            if field:match("traceparent") or field:match("trace_parent") or field:match("trace_id") or field:match("x-b3-traceid") or field:match("x-amzn-trace-id") or field:match("x-cloud-trace-context") then
                traceparent = record[field]
            elseif field:match("tracestate") or field:match("trace_state") or field:match("span_id") or field:match("x-b3-spanid") or field:match("x-b3-parentspanid") then
                tracestate = record[field]
            end
        end
    end

    -- Parse W3C traceparent header if present
    -- Format: version-trace-id-parent-id-flags
    if traceparent then
        local version, trace_id, parent_id, flags = traceparent:match("^(%x+)-(%x+)-(%x+)-(%x+)$")
        if version and trace_id and parent_id and flags then
            new_record["trace_id"] = trace_id
            new_record["span_id"] = parent_id
            new_record["trace_flags"] = flags
            new_record["trace_version"] = version
        end
    end

    -- Parse tracestate if present
    if tracestate then
        new_record["trace_state"] = tracestate
        -- Parse vendor-specific tracestate entries
        for vendor, value in tracestate:gmatch("([^=,]+)=([^,]+)") do
            new_record["trace_state_" .. vendor] = value
        end
    end

    -- Also check message field for embedded trace context
    local message = record["log"] or record["message"] or record["msg"] or ""
    if type(message) == "string" then
        -- Look for traceparent in message
        local tp = message:match("traceparent:([^%s,}]+)")
        if tp then
            local version, trace_id, parent_id, flags = tp:match("^(%x+)-(%x+)-(%x+)-(%x+)$")
            if version and trace_id and parent_id and flags then
                new_record["trace_id"] = trace_id
                new_record["span_id"] = parent_id
                new_record["trace_flags"] = flags
                new_record["trace_version"] = version
            end
        end

        -- Look for tracestate in message
        local ts = message:match("tracestate:([^%s,}]+)")
        if ts then
            new_record["trace_state"] = ts
            for vendor, value in ts:gmatch("([^=,]+)=([^,]+)") do
                new_record["trace_state_" .. vendor] = value
            end
        end

        -- Look for trace-id/span-id patterns
        local trace_id = message:match("trace[_-]?id[=: ]*([0-9a-fA-F]+)")
        if trace_id and #trace_id >= 16 then
            new_record["trace_id"] = trace_id:lower()
        end

        local span_id = message:match("span[_-]?id[=: ]*([0-9a-fA-F]+)")
        if span_id and #span_id >= 8 then
            new_record["span_id"] = span_id:lower()
        end
    end

    -- Check HTTP headers if present (for access logs)
    if record["http_headers"] then
        local headers = record["http_headers"]
        if type(headers) == "table" then
            if headers["traceparent"] then
                local version, trace_id, parent_id, flags = headers["traceparent"]:match("^(%x+)-(%x+)-(%x+)-(%x+)$")
                if version then
                    new_record["trace_id"] = trace_id
                    new_record["span_id"] = parent_id
                end
            end
            if headers["tracestate"] then
                new_record["trace_state"] = headers["tracestate"]
            end
        elseif type(headers) == "string" then
            -- Try to parse as JSON
            local ok, parsed = pcall(function() return cjson.decode(headers) end)
            if ok and parsed then
                if parsed["traceparent"] then
                    local version, trace_id, parent_id, flags = parsed["traceparent"]:match("^(%x+)-(%x+)-(%x+)-(%x+)$")
                    if version then
                        new_record["trace_id"] = trace_id
                        new_record["span_id"] = parent_id
                    end
                end
                if parsed["tracestate"] then
                    new_record["trace_state"] = parsed["tracestate"]
                end
            end
        end
    end

    -- Ensure trace_id and span_id are lowercase for consistency
    if new_record["trace_id"] then
        new_record["trace_id"] = new_record["trace_id"]:lower()
    end
    if new_record["span_id"] then
        new_record["span_id"] = new_record["span_id"]:lower()
    end

    return 1, timestamp, new_record
end