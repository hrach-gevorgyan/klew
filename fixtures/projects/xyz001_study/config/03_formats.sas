/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 03_formats.sas
  Purpose  : The study format catalogue. Built once per cut into LIBRARY.
  Author   : Statistical Programming
  Created  : 2023-04-11
  ----------------------------------------------------------------------------
  One definition per format, here and nowhere else. A format defined twice
  decides what a table says by run order, and each file reads correctly on
  its own — which is what makes it so hard to find by reading.
  ----------------------------------------------------------------------------*/

proc format library = library;

   /* Treatment, planned and actual. */
   value $trtf
      "PBO"   = "Placebo"
      "X10"   = "XYZ 10 mg"
      "X20"   = "XYZ 20 mg";

   value trtfn
      0 = "Placebo"
      1 = "XYZ 10 mg"
      2 = "XYZ 20 mg";

   /* Demography. */
   value $sexf
      "M" = "Male"
      "F" = "Female"
      "U" = "Unknown";

   value $racef
      "WHITE"                              = "White"
      "BLACK OR AFRICAN AMERICAN"          = "Black or African American"
      "ASIAN"                              = "Asian"
      "AMERICAN INDIAN OR ALASKA NATIVE"   = "American Indian or Alaska Native"
      "NATIVE HAWAIIAN OR OTHER PACIFIC ISLANDER" = "Native Hawaiian or Other Pacific Islander"
      "MULTIPLE"                           = "Multiple"
      "NOT REPORTED"                       = "Not Reported";

   value $ethnicf
      "HISPANIC OR LATINO"     = "Hispanic or Latino"
      "NOT HISPANIC OR LATINO" = "Not Hispanic or Latino"
      "NOT REPORTED"           = "Not Reported";

   value agegr1f
      1 = "<65"
      2 = "65-74"
      3 = ">=75";

   /* Disposition. */
   value $dcsreasf
      "COMPLETED"                   = "Completed"
      "ADVERSE EVENT"               = "Adverse Event"
      "DEATH"                       = "Death"
      "LACK OF EFFICACY"            = "Lack of Efficacy"
      "LOST TO FOLLOW-UP"           = "Lost to Follow-up"
      "PHYSICIAN DECISION"          = "Physician Decision"
      "PROTOCOL DEVIATION"          = "Protocol Deviation"
      "WITHDRAWAL BY SUBJECT"       = "Withdrawal by Subject"
      "STUDY TERMINATED BY SPONSOR" = "Sponsor Decision";

   /* Adverse events. */
   value $aesevf
      "MILD"     = "Mild"
      "MODERATE" = "Moderate"
      "SEVERE"   = "Severe";

   value $aerelf
      "NOT RELATED"     = "Not Related"
      "UNLIKELY"        = "Unlikely Related"
      "POSSIBLY"        = "Possibly Related"
      "PROBABLY"        = "Probably Related"
      "RELATED"         = "Related";

   value toxgrdf
      0 = "Grade 0"
      1 = "Grade 1"
      2 = "Grade 2"
      3 = "Grade 3"
      4 = "Grade 4";

   /* Analysis visits, in protocol order rather than alphabetical. */
   value avisitnf
      0  = "Baseline"
      2  = "Week 2"
      4  = "Week 4"
      8  = "Week 8"
      12 = "Week 12"
      24 = "Week 24"
      36 = "Week 36"
      52 = "Week 52"
      99 = "End of Treatment";

   /* Analysis populations. */
   value $ynf
      "Y" = "Yes"
      "N" = "No";

run;

%put NOTE: XYZ001 format catalogue built in LIBRARY.;
