/*----------------------------------------------------------------------
  Study    : ABC-001
  Program  : 00_formats.sas
  Purpose  : Study format catalog. Every downstream program that uses
             $SEXF. or AGEGR1F. depends on this file.
  Input    : none
  Output   : WORK.FORMATS (catalog)
  ----------------------------------------------------------------------*/

proc format library=work.formats;

   value $sexf
      "M" = "Male"
      "F" = "Female"
      other = "Unknown";

   value $trtf
      "PBO"   = "Placebo"
      "DRUGX" = "DRUGX 10 mg";

   value $agegr1f
      "<65"   = "< 65 years"
      ">=65"  = ">= 65 years"
      "Missing" = "Missing";

run;
