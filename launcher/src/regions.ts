const supportedRegions = "AR AT AU BE BG BO BR CA CH CL CO CR CZ DE DK DO EC EE EG ES FI FR GB GH GR GT HK HN HR HU ID IE IL IN IS IT JP KE KR LT LU LV MA MX MY NG NL NO NZ PA PE PH PK PL PT PY RO RS SA SE SG SI SK SV TH TR TW UA US UY VN ZA".split(" ");
const names = new Intl.DisplayNames([navigator.language || "en"], { type: "region" });
export const regionOptions = supportedRegions.map(code => ({ value: code, label: names.of(code) || code }))
  .sort((a,b) => a.label.localeCompare(b.label));
export function deviceRegion() {
  try {
    const region = new Intl.Locale(navigator.language).maximize().region;
    return region && supportedRegions.includes(region) ? region : null;
  } catch { return null; }
}
