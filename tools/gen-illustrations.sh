#!/usr/bin/env bash
set -euo pipefail

PROMPTS_DIR="tools/prompts"
ASSETS_DIR="assets"

generate_svg() {
    local prompt_file="$1"
    local output_file="$2"
    local theme="${3:-light}"

    if [ ! -f "$prompt_file" ]; then
        echo "Error: Prompt file '$prompt_file' not found." >&2
        return 1
    fi

    local common_rules=""
    if [ -f "$PROMPTS_DIR/common_rules.txt" ]; then
        common_rules=$(cat "$PROMPTS_DIR/common_rules.txt")
    fi

    local prompt
    prompt=$(cat "$prompt_file")
    local full_prompt="${common_rules}"$'\n\n'"${prompt}"$'\n\n'"Generate the ${theme} theme version conforming strictly to the contract. Output ONLY the standalone <svg>...</svg> element."

    local max_attempts=3
    local attempt=1
    local success=0

    while [ "$attempt" -le "$max_attempts" ]; do
        echo "Attempt $attempt/$max_attempts: Generating $output_file via agy ($theme theme)..."
        local raw=""
        if raw=$(agy -p "$full_prompt" --model gemini-3.8-flash --effort high --disable-slash-commands 2>/dev/null); then
            # Extract SVG
            local svg
            svg=$(echo "$raw" | sed -n '/<svg/,/<\/svg>/p')
            if [ -n "$svg" ]; then
                local tmp_file
                tmp_file=$(mktemp)
                echo "$svg" > "$tmp_file"

                # Pre-flight XML check
                if xmllint --noout "$tmp_file" 2>/dev/null; then
                    local size
                    size=$(wc -c < "$tmp_file" | tr -d ' ')
                    if [ "$size" -le 16384 ]; then
                        mkdir -p "$(dirname "$output_file")"
                        mv "$tmp_file" "$output_file"
                        echo "Successfully saved to $output_file ($size bytes)"
                        success=1
                        break
                    else
                        echo "Warning: output exceeds 16KB ($size bytes), retrying..."
                    fi
                else
                    echo "Warning: generated SVG failed XML validation, retrying..."
                fi
                rm -f "$tmp_file"
            fi
        fi
        attempt=$((attempt + 1))
    done

    if [ "$success" -ne 1 ]; then
        echo "Error: failed to generate valid contract-conforming SVG after $max_attempts attempts for $output_file" >&2
        return 1
    fi
}

export -f generate_svg

main() {
    case "${1:-all}" in
        generate)
            if [ "$#" -lt 3 ]; then
                echo "Usage: $0 generate <prompt_file> <output_file> [light|dark]" >&2
                exit 1
            fi
            generate_svg "$2" "$3" "${4:-light}"
            ;;
        validate)
            echo "Running illustration contract test..."
            rtk cargo test --test illustration_contract
            ;;
        all)
            echo "MacCare illustration pipeline ready."
            echo "Run '$0 generate <prompt> <output> [theme]' to generate an asset using agy."
            echo "Run '$0 validate' to verify all assets satisfy the strict contract test."
            ;;
        *)
            echo "Unknown command: $1" >&2
            echo "Commands: generate, validate, all" >&2
            exit 1
            ;;
    esac
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
    main "$@"
fi
