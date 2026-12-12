-- Turns links between the guide's Markdown files into links between its HTML pages, and links to
-- other files in the repository into links to them on GitHub.
local repo = "https://github.com/muzammil5539/agent-control-centre/blob/main/"

local function fix(target)
  if target:match("^%a+:") or target:sub(1, 1) == "#" then
    return target
  end
  local path, anchor = target:match("^([^#]*)(#?.*)$")
  if path:match("^[%w%-]+%.md$") then
    if path == "README.md" then
      return "index.html" .. anchor
    end
    return path:gsub("%.md$", ".html") .. anchor
  end
  if path:match("^%.%./%.%./") then
    return repo .. path:sub(7) .. anchor
  end
  if path:match("^%.%./") and not path:match("%.png$") and not path:match("%.gif$") then
    return repo .. "docs/" .. path:sub(4) .. anchor
  end
  return target
end

function Link(el)
  el.target = fix(el.target)
  return el
end
