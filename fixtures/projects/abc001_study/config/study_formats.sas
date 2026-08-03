/*---------------------------------------------------------------------------
  study_formats.sas — study-level formats.

  STATUS: not executed in SAS. Written by hand; reading-validated only.
  ---------------------------------------------------------------------------*/

proc format library = work;

   value $sexf
      "M" = "Male"
      "F" = "Female"
      "U" = "Unknown"
      other = "Missing";

   value $trtf
      "PBO"  = "Placebo"
      "A50"  = "ABC123 50 mg"
      "A100" = "ABC123 100 mg";

   value $agegr
      "1" = "<65 years"
      "2" = "65-74 years"
      "3" = ">=75 years";

   value $racef
      "WHITE"                     = "White"
      "BLACK OR AFRICAN AMERICAN" = "Black or African American"
      "ASIAN"                     = "Asian"
      "OTHER"                     = "Other";

   value sevf
      1 = "Mild"
      2 = "Moderate"
      3 = "Severe";

   value $ynf
      "Y" = "Yes"
      "N" = "No"
      other = "";

   value pvalf
      low   -< 0.001 = "<0.001"
      0.001 -  0.999 = [6.3]
      other          = "  NE";

   value $shiftf
      "L" = "Low"
      "N" = "Normal"
      "H" = "High";

run;
