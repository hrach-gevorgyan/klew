/* NEAR-MISS — two formats, two names. Defining several formats in one
   catalog is ordinary and must not fire. */
proc format;
   value $sexf
      "M" = "Male"
      "F" = "Female";

   value $trtf
      "A" = "Active"
      "P" = "Placebo";
run;
